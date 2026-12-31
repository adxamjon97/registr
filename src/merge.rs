//! The chosen changes of another configuration put into ours. Everything is made in a copy beside it and read there; our files change only when it loads, and an old copy of them brings all back.
use crate::change::{self, Draft};
use crate::compare::{in_words, indent, At, Comparison, Mark, Pair, Side, What, Who};
use crate::compare_names::{path, places, said, Name};
use crate::compare_side::Progress;
use crate::fast::together;
use crate::join::Pick;
use crate::meta::{self, Kind};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

type R<T> = Result<T, String>;

/// `Join`: what only one side has changed is taken from it, what both have changed is asked about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule { Take, Keep, Join }
/// What a person has decided: a rule for every node, and whose text goes into each dispute (the node, the number of the dispute in it).
#[derive(Clone, Debug, Default)]
pub struct Plan { pub rules: Vec<Rule>, pub settled: HashMap<(usize, usize), Pick> }
/// A place that a person has to settle.
#[derive(Clone, Debug, PartialEq)]
pub struct Question { pub node: usize, pub place: usize, pub title: String, pub own: String, pub other: String }
/// Something that is named and will not be there. `node`: the object in the tree, so that it can be taken or kept as well.
#[derive(Clone, Debug, PartialEq)]
pub struct Missing { pub what: String, pub files: Vec<String>, pub node: Option<usize> }
/// How many files have changed, and where their old versions are.
#[derive(Clone, Debug, PartialEq)]
pub struct Done { pub files: usize, pub safe: PathBuf }
/// Why nothing was changed.
#[derive(Clone, Debug, PartialEq)]
pub enum Stop { Disputes { all: Vec<Question> }, Missing { all: Vec<Missing> }, Failed { why: String } }
impl From<String> for Stop { fn from(why: String) -> Self { Self::Failed { why } } }
impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Failed { why } => write!(f, "{why}"),
            Self::Disputes { all } => { writeln!(f, "{}", t!("Обе стороны изменили одно и то же, решите сами: {n}", n = all.len()))?; all.iter().try_for_each(|q| writeln!(f, "  {}", q.title)) }
            Self::Missing { all } => { writeln!(f, "{}", t!("Взятое ссылается на то, чего не будет: {n}", n = all.len()))?; all.iter().try_for_each(|m| writeln!(f, "  {}: {}", m.what, m.files.join(", "))) }
        }
    }
}
/// Whether links to what is not there stop the merge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Links { Checked, Allowed }

/// What becomes of one change.
enum Effect { Nothing, Take, Text { text: String }, Open }

impl Plan {
    /// One rule for all; `None`: modules are joined, the rest is taken, and what only we have stays.
    pub fn of(c: &Comparison, all: Option<Rule>) -> Self { Self { rules: (0..c.nodes.len()).map(|n| all.unwrap_or_else(|| Self::usual(c, n))).collect(), settled: HashMap::new() } }
    /// The rule of a change that nobody has touched.
    pub fn usual(c: &Comparison, n: usize) -> Rule {
        let x = &c.nodes[n];
        match (x.who, x.mark, x.what) {
            (Who::Own, ..) => Rule::Keep,
            (Who::Both, ..) => Rule::Join,
            (_, Mark::Changed, What::Module) => Rule::Join,
            (Who::Nobody, Mark::Removed, _) => Rule::Keep,
            // the data of support and names of the configuration are not of the changes one wants
            (Who::Nobody, _, What::File) if x.title == "Ext/ParentConfigurations.bin" => Rule::Keep,
            _ => Rule::Take,
        }
    }
    /// The rule of a node: of a group what its changes have in common.
    pub fn rule(&self, c: &Comparison, n: usize) -> Rule {
        let all: Vec<Rule> = c.leaves(n).map(|k| self.rules[k]).collect();
        if all.contains(&Rule::Take) { Rule::Take } else if all.contains(&Rule::Join) { Rule::Join } else { Rule::Keep }
    }
    /// Sets the rule for a node and all under it; a module that both have is joined rather than taken when a whole object is.
    pub fn set(&mut self, c: &Comparison, n: usize, rule: Rule) {
        for k in c.leaves(n).collect::<Vec<_>>() { self.rules[k] = rule; if rule != Rule::Join { self.settled.retain(|s, _| s.0 != k) } }
    }
    /// The usual rules again, for a node that comes back; a change of ours that a person wants gone is taken.
    pub fn on(&mut self, c: &Comparison, n: usize) {
        let all: Vec<usize> = c.leaves(n).collect();
        all.iter().for_each(|k| self.rules[*k] = Self::usual(c, *k));
        if all.iter().all(|k| self.rules[*k] == Rule::Keep) { all.iter().for_each(|k| self.rules[*k] = Rule::Take) }
    }
}

impl Comparison {
    fn effect(&self, plan: &Plan, n: usize) -> R<Effect> {
        let x = &self.nodes[n];
        Ok(match plan.rules[n] {
            _ if x.group => Effect::Nothing,
            Rule::Keep => Effect::Nothing,
            Rule::Take => Effect::Take,
            Rule::Join => match (x.who, x.mark) {
                (Who::Own, _) | (Who::Nobody, Mark::Removed) => Effect::Nothing,
                (Who::Other, _) | (Who::Nobody, Mark::Added) => Effect::Take,
                _ => match self.joined(n)? {
                    Some(j) => j.text(|k| plan.settled.get(&(n, k)).copied()).map_or(Effect::Open, |text| Effect::Text { text }),
                    None => match plan.settled.get(&(n, 0)) { Some(Pick::Own) => Effect::Nothing, Some(Pick::Other) => Effect::Take, None => Effect::Open },
                },
            },
        })
    }
    /// The way to a node in words: `Документ.Продажа, Модуль объекта`.
    pub fn way(&self, n: usize) -> String { let mut v = vec![]; let mut at = Some(n); while let Some(k) = at { v.push(self.nodes[k].title.as_str()); at = self.nodes[k].up } v.reverse(); v.join(", ") }
    /// Everything that is not settled yet.
    pub fn questions(&self, plan: &Plan) -> R<Vec<Question>> {
        let all: Vec<usize> = (0..self.nodes.len()).filter(|n| !self.nodes[*n].group && plan.rules[*n] == Rule::Join).collect();
        let found = together(&all, |n| self.asked(plan, *n));
        Ok(found.into_iter().collect::<R<Vec<_>>>()?.into_iter().flatten().collect())
    }
    /// What is not settled in one node.
    pub fn asked(&self, plan: &Plan, n: usize) -> R<Vec<Question>> {
        if !matches!(self.effect(plan, n)?, Effect::Open) { return Ok(vec![]) }
        let way = self.way(n);
        let Some(j) = self.joined(n)? else { let [own, other] = self.texts(n)?; return Ok(vec![Question { node: n, place: 0, title: way, own, other }]) };
        Ok(j.disputes().enumerate().filter(|(k, _)| !plan.settled.contains_key(&(n, *k))).map(|(place, d)| Question { node: n, place, title: format!("{way}, {}", if d.title.is_empty() { t!("текст вне методов") } else { &d.title }), own: d.own.join("\n"), other: d.other.join("\n") }).collect())
    }

    /// Puts the chosen changes into our dump, all of them or none.
    pub fn merge(&self, plan: &Plan, links: Links, p: &Progress) -> Result<Done, Stop> {
        let root = &self.own.root;
        p.begin(t!("Проверяю споры"), 0)?;
        let all = self.questions(plan)?;
        if !all.is_empty() { return Err(Stop::Disputes { all }) }
        self.fresh()?;

        p.begin(t!("Готовлю копию рядом"), 0)?;
        let name = root.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let copy = Beside::make(&root.with_file_name(format!(".{name}.merge-{}", std::process::id())), &self.own)?;
        let gone = Work { c: self, plan, copy: &copy.0 }.apply(p)?;

        p.begin(t!("Проверяю ссылки"), 0)?;
        let now = Side::scan(&copy.0)?;
        let changed = self.changed(&now)?;
        if links == Links::Checked { let all = self.missing(&now, &changed, &gone)?; if !all.is_empty() { return Err(Stop::Missing { all }) } }

        p.begin(t!("Загружаю объединённую конфигурацию"), 0)?;
        let ours = |x: String| x.replace(&copy.0.display().to_string(), &root.display().to_string());
        meta::load(&copy.0).map_err(|x| t!("После объединения конфигурация не загружается, ничего не изменено. {x}", x = ours(x)))?;
        p.go_on()?;
        self.fresh()?;

        p.begin(t!("Записываю"), 0)?;
        let files = changed.len();
        let safe = commit(&self.own, &copy.0, &changed)?;
        Ok(Done { files, safe })
    }
    /// Somebody may have worked in our folder since it was compared.
    fn fresh(&self) -> R<()> { if Side::scan(&self.own.root)?.files == self.own.files { Ok(()) } else { Err(t!("Файлы конфигурации изменились после сравнения. Сравните заново").into()) } }
    /// Files that are not as they were; hard links have the time and the size of the old ones.
    fn changed(&self, now: &Side) -> R<BTreeMap<String, Mark>> {
        let mut out = BTreeMap::new();
        for (f, s) in &now.files {
            let mark = match self.own.files.get(f) { None => Mark::Added, Some(was) if was == s => continue, Some(_) => if self.own.bytes(f)? == now.bytes(f)? { continue } else { Mark::Changed } };
            out.insert(f.clone(), mark);
        }
        out.extend(self.own.files.keys().filter(|f| !now.files.contains_key(*f)).map(|f| (f.clone(), Mark::Removed)));
        Ok(out)
    }
    /// Names that new texts say and nobody has; `gone`: parts of objects that were taken away.
    fn missing(&self, now: &Side, changed: &BTreeMap<String, Mark>, gone: &[String]) -> R<Vec<Missing>> {
        let names = |s: &Side| -> HashSet<Name> { s.units.iter().filter(|u| !u.name.contains('.')).map(|u| (u.tag, u.name.to_lowercase())).collect() };
        let (ours, theirs, have) = (names(&self.own), names(&self.other), names(now));
        let left: HashSet<Name> = ours.difference(&have).cloned().collect();
        let lost: HashSet<Name> = theirs.difference(&have).cloned().chain(left.iter().cloned()).collect();
        // what has gone may be named by any file, the rest only by new texts
        let whole = !left.is_empty() || !gone.is_empty();
        let texts: Vec<&String> = now.files.keys().filter(|f| (f.ends_with(".xml") || f.ends_with(".bsl")) && (whole || changed.contains_key(*f))).collect();
        let found = together(&texts, |f| -> R<BTreeSet<String>> {
            let t = now.text(f)?.unwrap_or_default();
            let code = f.ends_with(".bsl");
            let mut v = said(&t, code, &lost);
            // our text may have had such a name before
            if !v.is_empty() && self.own.files.contains_key(*f) { let was = said(&self.own.text(f)?.unwrap_or_default(), code, &lost); v.retain(|x| left.contains(x) || !was.contains(x)) }
            let mut v: BTreeSet<String> = v.into_iter().map(|(tag, low)| self.own.units.iter().chain(&self.other.units).find(|u| u.tag == tag && u.name.to_lowercase() == low).map_or(low, |u| format!("{}.{}", u.tag, u.name))).collect();
            if !code { v.extend(gone.iter().filter(|g| path(&t, g)).cloned()) }
            Ok(v)
        });
        let mut all: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (f, v) in texts.iter().zip(found) { for x in v? { all.entry(x).or_default().push(f.to_string()) } }
        Ok(all.into_iter().map(|(what, files)| { let what = in_words(&what); let node = (0..self.nodes.len()).find(|n| self.nodes[*n].up.is_none() && self.nodes[*n].title == what); Missing { what, files, node } }).collect())
    }
}

/// A copy of our dump made of hard links: a file in it is never written into, a new one takes its place.
struct Beside(PathBuf);
impl Drop for Beside { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
impl Beside {
    fn make(at: &Path, of: &Side) -> R<Self> {
        let bad = |p: &Path| { let p = p.display().to_string(); move |e: std::io::Error| format!("{p}: {e}") };
        let _ = fs::remove_dir_all(at);
        fs::create_dir_all(at).map_err(bad(at))?;
        let copy = Self(at.into());
        let mut dirs = HashSet::new();
        for f in of.files.keys() {
            let (from, to) = (of.root.join(f), at.join(f));
            if let Some(d) = to.parent() { if dirs.insert(d.to_path_buf()) { fs::create_dir_all(d).map_err(bad(d))? } }
            if fs::hard_link(&from, &to).is_err() { fs::copy(&from, &to).map_err(bad(&from))?; }
        }
        Ok(copy)
    }
}
/// A whole file or none: what was under this name stays as it is for those who have a link to it.
fn put(to: &Path, b: &[u8]) -> R<()> {
    let bad = |e: std::io::Error| format!("{}: {e}", to.display());
    if let Some(d) = to.parent() { fs::create_dir_all(d).map_err(bad)? }
    let new = PathBuf::from(format!("{}.new", to.display()));
    fs::write(&new, b).and_then(|_| fs::rename(&new, to)).map_err(bad)
}
/// A file with the folders that it leaves empty.
fn take_away(root: &Path, file: &str) -> R<()> {
    let p = root.join(file);
    match fs::remove_file(&p) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("{}: {e}", p.display())), _ => {} }
    for d in p.ancestors().skip(1).take_while(|d| *d != root) { if fs::remove_dir(d).is_err() { break } }
    Ok(())
}

struct Edit { range: Range<usize>, text: String, wrap: Option<&'static str> }
/// Changes of one file, each at its place of the old text; the rest stays to the last byte.
fn edited(t: &str, mut all: Vec<Edit>) -> R<String> {
    let nl = if t.contains("\r\n") { "\r\n" } else { "\n" };
    // new children of an element that has none come in it together
    let mut whole: Vec<Edit> = vec![];
    for e in std::mem::take(&mut all) {
        let Some(tag) = e.wrap else { whole.push(e); continue };
        match whole.iter_mut().find(|w| w.wrap == e.wrap && w.range == e.range) {
            Some(w) => { let deep = indent(t, e.range.start); let at = w.text.rfind("</").unwrap_or(w.text.len()) - nl.len() - deep.len(); w.text.insert_str(at, &format!("{nl}{deep}\t{}", e.text)) }
            None => {
                let deep = indent(t, e.range.start);
                let old = &t[e.range.clone()];
                let head = old.find('>').map_or(format!("<{tag}>"), |i| format!("{}>", old[..i].trim_end_matches('/').trim_end()));
                let name: String = head[1..].chars().take_while(|c| !c.is_whitespace() && *c != '>').collect();
                let lead = if old.is_empty() { format!("{nl}{deep}") } else { String::new() };
                whole.push(Edit { text: format!("{lead}{head}{nl}{deep}\t{}{nl}{deep}</{name}>", e.text), ..e })
            }
        }
    }
    whole.sort_by_key(|e| (e.range.start, e.range.end));
    let (mut out, mut at) = (String::with_capacity(t.len()), 0);
    for e in whole {
        if e.range.start < at { return Err(t!("Изменения одного места файла мешают друг другу").into()) }
        out.push_str(&t[at..e.range.start]);
        out.push_str(&e.text);
        at = e.range.end;
    }
    out.push_str(&t[at..]);
    Ok(out)
}

struct Work<'a> { c: &'a Comparison, plan: &'a Plan, copy: &'a Path }
impl Work<'_> {
    fn copied(&self, f: &Pair) -> R<()> {
        match &f.other { Some(o) => put(&self.copy.join(&f.own), &self.c.other.bytes(o)?), None => take_away(self.copy, &f.own) }
    }
    fn draft(&self, file: &str) -> R<Draft> { Draft::open(&self.copy.join(file)) }
    /// Everything that was chosen, in the copy. Gives paths of the parts of objects that have gone.
    fn apply(&self, p: &Progress) -> R<Vec<String>> {
        let c = self.c;
        let mut edits: BTreeMap<&str, Vec<Edit>> = BTreeMap::new();
        let (mut goes, mut inner, mut renames, mut comes, mut gone) = (vec![], vec![], vec![], vec![], vec![]);
        for (n, x) in c.nodes.iter().enumerate() {
            let text = match c.effect(self.plan, n)? { Effect::Nothing => continue, Effect::Take => None, Effect::Text { text } => Some(text), Effect::Open => return Err(t!("Спор не решён: {way}", way = c.way(n))) };
            match &x.at {
                At::Up => {}
                At::Xml { file, range, text, wrap } => {
                    edits.entry(file).or_default().push(Edit { range: range.clone(), text: text.clone(), wrap: *wrap });
                    x.files.iter().try_for_each(|f| self.copied(f))?;
                    if (x.what, x.mark) == (What::Part, Mark::Removed) { gone.extend(self.path(n)) }
                }
                At::File => match (text, x.files.first()) {
                    (Some(t), Some(f)) => self.module(f, &t)?,
                    _ => x.files.iter().try_for_each(|f| self.copied(f))?,
                },
                At::Listed { list, .. } => match x.mark { Mark::Removed => goes.push(n), _ if x.up.is_some() => inner.push(n), _ => comes.push((list.matches('/').count(), n)) },
                At::Rename { path, .. } => renames.push((std::cmp::Reverse(path.matches('.').count()), n)),
            }
        }
        p.go_on()?;
        for (f, v) in edits {
            let at = self.copy.join(f);
            let t = change::read_raw(&at)?;
            let body = t.strip_prefix('\u{feff}').unwrap_or(&t);
            let new = edited(body, v)?;
            meta::parse(&at, &new)?;
            put(&at, format!("{}{new}", if body.len() < t.len() { "\u{feff}" } else { "" }).as_bytes())?;
        }

        let line = |n: usize| if let At::Listed { list, tag, name } = &c.nodes[n].at { Some((list, tag, name)) } else { None };
        // the innermost first: a file that lists them may go, too
        goes.sort_by_key(|n| std::cmp::Reverse(line(*n).map_or(0, |l| l.0.len())));
        for n in goes {
            let Some((list, tag, name)) = line(n) else { continue };
            let mut d = self.draft(list)?;
            d.unlist(tag, name)?;
            d.save()?;
            c.nodes[n].files.iter().try_for_each(|f| self.copied(f))?;
            let path = if c.nodes[n].up.is_none() && list == "Configuration.xml" { format!("{tag}.{name}") } else { self.path(n).unwrap_or_default() };
            if c.nodes[n].up.is_some() { gone.push(path.clone()) }
            // rights of roles and contents of subsystems lose a line without harm
            for dir in ["Roles", "Subsystems"].map(|d| self.copy.join(d)).iter().filter(|d| d.is_dir()) {
                change::each(dir, &mut |p| { if p.extension().is_some_and(|e| e == "xml") && change::read_raw(p)?.contains(&path) { let mut d = Draft::open(p)?; change::forget(&mut d, &path)?; d.save()? } Ok(()) })?
            }
        }
        inner.into_iter().try_for_each(|n| self.come(n))?;
        p.go_on()?;
        renames.sort();
        for (_, n) in renames { if let At::Rename { list, tag, path, old, new } = &c.nodes[n].at { self.rename(list, tag, path, old, new)? } }
        comes.sort();
        comes.into_iter().try_for_each(|(_, n)| self.come(n))?;
        Ok(gone)
    }
    /// `Catalog.Товары.Attribute.Цена` of a part of an object.
    fn path(&self, n: usize) -> Option<String> {
        let x = &self.c.nodes[n];
        let mut names = vec![];
        let mut at = Some(n);
        while let Some(k) = at {
            let y = &self.c.nodes[k];
            // titles say `Реквизит «Цена»`, that of an object `Справочник.Товары`
            let name = match y.up { Some(_) => y.title.split_once('«')?.1.split_once('»')?.0.to_string(), None => y.title.split(" → ").next()?.split_once('.')?.1.to_string() };
            names.push(format!("{}.{name}", y.tag));
            at = y.up;
        }
        names.reverse();
        Some(names.join(".")).filter(|_| x.up.is_some())
    }
    fn module(&self, f: &Pair, t: &str) -> R<()> {
        let was = change::read_raw(&self.copy.join(&f.own))?;
        let reads = |t: &str| crate::parser::parse_module("", t, &HashSet::new()).map(|_| ()).map_err(|x| format!("{x:?}"));
        let theirs = f.other.as_ref().map(|o| self.c.other.text(o)).transpose()?.flatten().unwrap_or_default();
        if let Err(x) = reads(t) { if reads(was.trim_start_matches('\u{feff}')).is_ok() && reads(&theirs).is_ok() { return Err(t!("{file}: соединённый модуль не разбирается, возьмите одну из сторон. {x}", file = f.own, x)) } }
        let t = if was.contains("\r\n") { t.replace('\n', "\r\n") } else { t.into() };
        put(&self.copy.join(&f.own), format!("{}{t}", if was.starts_with('\u{feff}') { "\u{feff}" } else { "" }).as_bytes())
    }
    /// A new object with its files and its line in the list.
    fn come(&self, n: usize) -> R<()> {
        let x = &self.c.nodes[n];
        let At::Listed { list, tag, name } = &x.at else { return Ok(()) };
        if !self.copy.join(list).is_file() { return Err(t!("{title}: сначала возьмите то, в чём он находится", title = x.title)) }
        if x.files.first().is_some_and(|f| self.copy.join(&f.own).exists()) { return Err(t!("{title}: такое имя уже есть у другого объекта этой конфигурации", title = x.title)) }
        let mut d = self.draft(list)?;
        d.enlist(tag, name)?;
        x.files.iter().try_for_each(|f| self.copied(f))?;
        d.save()
    }
    fn rename(&self, list: &str, tag: &str, path: &str, old: &str, new: &str) -> R<()> {
        if let (Some(k), "Configuration.xml") = (Kind::by_tag(tag), list) { return change::rename(self.copy, k, old, new).map(|_| ()) }
        // those that the module `change` does not know: their files, their line and what names them in XML
        let folder = match crate::compare::folders().find(|f| f.2 == tag) { Some(f) => f.0, None => match tag { "Form" => "Forms", "Template" => "Templates", _ => "Recalculations" } };
        let dir = if list == "Configuration.xml" { self.copy.join(folder) } else { self.copy.join(list.trim_end_matches(".xml")).join(folder) };
        let (from, to) = (dir.join(format!("{old}.xml")), dir.join(format!("{new}.xml")));
        if to.exists() && old.to_lowercase() != new.to_lowercase() { return Err(t!("{title}: такое имя уже есть у другого объекта этой конфигурации", title = new)) }
        let mut d = Draft::open(&from)?;
        d.call(new)?;
        d.save()?;
        let mut d = self.draft(list)?;
        d.relist(tag, old, new)?;
        d.save()?;
        let go = |a: PathBuf, b: PathBuf| fs::rename(&a, &b).map_err(|e| format!("{}: {e}", a.display()));
        go(from, to)?;
        if dir.join(old).is_dir() { go(dir.join(old), dir.join(new))? }
        let other = format!("{}.{new}", path.rsplit_once('.').map_or("", |p| p.0));
        change::each(self.copy, &mut |p| {
            if !p.extension().is_some_and(|e| e == "xml") { return Ok(()) }
            let mut t = change::read_raw(p)?;
            let all: Vec<usize> = places(&t, path).collect();
            if all.is_empty() { return Ok(()) }
            for i in all.into_iter().rev() { t.replace_range(i..i + path.len(), &other) }
            put(p, t.as_bytes())
        })
    }
}

fn hash(b: &[u8]) -> String { use sha2::Digest; crate::value::hex(&sha2::Sha256::digest(b)) }
/// Where old versions of the files of a configuration are kept.
fn kept(root: &Path) -> PathBuf {
    let path = root.canonicalize().unwrap_or(root.into());
    let key = path.to_string_lossy().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    crate::source::cache().join("merged").join(format!("{}-{key:016x}", path.file_name().unwrap_or_default().to_string_lossy()))
}
/// So many merges can be put back, one after another.
const KEPT: usize = 5;
const LIST: &str = "files.txt";
/// A line of the list: what was done to a file, the hash of what it was and of what it has become.
struct Kept { mark: Mark, was: String, now: String, file: String }
fn merges(root: &Path) -> Vec<PathBuf> { let mut v: Vec<PathBuf> = fs::read_dir(kept(root)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.join(LIST).is_file()).collect(); v.sort(); v }

/// Our files take the places of old ones, which are kept first. A failure puts all of them back.
fn commit(own: &Side, copy: &Path, changed: &BTreeMap<String, Mark>) -> R<PathBuf> {
    let at = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO).as_millis();
    let safe = kept(&own.root).join(format!("{at:016}"));
    let mut list = String::new();
    for (f, mark) in changed {
        let was = if *mark == Mark::Added { String::from("-") } else { let b = own.bytes(f)?; put(&safe.join("files").join(f), &b)?; hash(&b) };
        let now = if *mark == Mark::Removed { "-".into() } else { let p = copy.join(f); hash(&fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?) };
        list += &format!("{was}\t{now}\t{f}\n");
    }
    put(&safe.join(LIST), list.as_bytes())?;
    let done = changed.iter().try_for_each(|(f, mark)| -> R<()> {
        if *mark == Mark::Removed { return take_away(&own.root, f) }
        let to = own.root.join(f);
        let bad = |e: std::io::Error| format!("{}: {e}", to.display());
        if let Some(d) = to.parent() { fs::create_dir_all(d).map_err(bad)? }
        fs::rename(copy.join(f), &to).map_err(bad)
    });
    if let Err(x) = done { return Err(match undo(&own.root) { Ok(_) => t!("Не записано, всё возвращено. {x}", x), Err(y) => t!("Не записано: {x}. Старые файлы лежат в {safe}: {y}", x, safe = safe.display(), y) }) }
    let old = merges(&own.root);
    old.iter().take(old.len().saturating_sub(KEPT)).for_each(|p| { let _ = fs::remove_dir_all(p); });
    Ok(safe)
}
/// Whether there is a merge to put back.
pub fn undoable(root: &Path) -> bool { !merges(root).is_empty() }
/// Puts back the last merge; gives the number of files. Files that were changed after it are not touched: then nothing is.
pub fn undo(root: &Path) -> R<usize> {
    let safe = merges(root).pop().ok_or(t!("Возвращать нечего: объединений не было"))?;
    let all: Vec<Kept> = change::read_raw(&safe.join(LIST))?.lines().filter_map(|l| { let mut p = l.splitn(3, '\t').map(String::from); let (was, now, file) = (p.next()?, p.next()?, p.next()?); Some(Kept { mark: match (was.as_str(), now.as_str()) { ("-", _) => Mark::Added, (_, "-") => Mark::Removed, _ => Mark::Changed }, was, now, file }) }).collect();
    // a file may still be as before, if the program fell in the middle of its work
    let other: Vec<&str> = all.iter().filter(|k| { let h = fs::read(root.join(&k.file)).map_or("-".into(), |b| hash(&b)); h != k.now && h != k.was }).map(|k| k.file.as_str()).collect();
    if !other.is_empty() { return Err(t!("После объединения эти файлы меняли, вернуть нельзя: {files}", files = other.join(", "))) }
    for k in &all {
        if k.mark == Mark::Added { take_away(root, &k.file)?; continue }
        let p = safe.join("files").join(&k.file);
        put(&root.join(&k.file), &fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?)?;
    }
    let _ = fs::remove_dir_all(&safe);
    Ok(all.len())
}
