//! Pages of a configuration, made of its metadata, with texts written by hand from `docs/site/<configuration>/<object>.<language>.md` on top.
use super::{Group, LANGS, Page, Part, Site, a, icon, labels, links, md, slug, text, w};
use crate::meta::{Config, Field, Kind, MetaObj, N, Role, Tab, Ty, child, parse, read, txt, words};
use md::esc;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// A configuration that has its pages: for the home page.
pub(crate) struct Known { pub title: String, pub icon: String, pub path: String, /** What a new user reads first. */ pub first: Option<String>, pub objects: usize, pub id: String }
/// The name of its folder in the site.
pub(crate) fn short(p: &Path) -> String {
    let full = p.canonicalize().unwrap_or_else(|_| p.into());
    slug(&if full.is_file() { full.file_stem() } else { full.file_name() }.map(|n| n.to_string_lossy().to_string()).unwrap_or_default()).to_lowercase()
}
/// The folder of texts written by hand: beside the program that is worked on, or above the configuration.
fn beside(cfg: &Path, id: &str) -> Option<PathBuf> {
    let full = cfg.canonicalize().unwrap_or_else(|_| cfg.into());
    std::env::current_dir().ok().into_iter().chain(full.ancestors().map(Path::to_path_buf)).map(|d| d.join("docs/site").join(id)).find(|d| d.is_dir())
}
struct Text { name: String, file: PathBuf, own: String }
/// `Реализация.uz.md`; a text that a language does not have is taken from another one.
fn texts(dir: Option<&Path>, code: &str) -> Vec<Text> {
    let mut m: HashMap<String, (usize, PathBuf)> = HashMap::new();
    let order = [code, "ru", "en", "uz"];
    for e in dir.and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
        let f = e.file_name().to_string_lossy().to_string();
        let Some((name, lang)) = f.strip_suffix(".md").and_then(|x| x.rsplit_once('.')) else { continue };
        let Some(k) = order.iter().position(|x| *x == lang) else { continue };
        if m.get(name).is_none_or(|x| k < x.0) { m.insert(name.into(), (k, e.path())); }
    }
    let mut v: Vec<Text> = m.into_iter().filter_map(|(name, (_, p))| Some(Text { name, own: read(&p).ok()?, file: p })).collect();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}
/// Rights by the name of an object in lower case: role and names of its rights; `true`: with a condition on rows.
type Rights = HashMap<String, Vec<(usize, HashSet<String>, bool)>>;
fn roles(root: &Path, lang: &str) -> Result<(Vec<String>, Rights), String> {
    let (mut names, mut o) = (vec![], Rights::new());
    let mut files: Vec<PathBuf> = std::fs::read_dir(root.join("Roles")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "xml")).collect();
    files.sort();
    for p in files {
        let name = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let own = p.with_extension("").join("Ext/Rights.xml");
        if !own.exists() { continue }
        let t = read(&p)?;
        let d = parse(&p, &t)?;
        let title = d.descendants().find(|n| n.tag_name().name() == "Synonym").map(|s| words(s, lang)).filter(|s| !s.is_empty()).unwrap_or_else(|| crate::ui::label(&name));
        let t = read(&own)?;
        let d = parse(&own, &t)?;
        let k = names.len();
        names.push(title);
        for x in d.root_element().children().filter(|x| x.tag_name().name() == "object") {
            let of = txt(x, "name").to_lowercase();
            if of.matches('.').count() != 1 { continue }
            let given = || x.children().filter(|r| r.tag_name().name() == "right" && txt(*r, "value") == "true");
            let set: HashSet<String> = given().map(|r| txt(r, "name")).collect();
            if !set.is_empty() { o.entry(of).or_default().push((k, set, given().any(|r| child(r, "restrictionByCondition").is_some()))) }
        }
    }
    Ok((names, o))
}
/// What the file of an object says besides `MetaObj`.
#[derive(Default)]
struct Said { note: String, /** Tooltips: `цена`, `товары.`, `товары.цена`. */ tips: HashMap<String, String> }
fn said(o: &MetaObj, lang: &str) -> Said {
    let mut s = Said::default();
    let p = PathBuf::from(format!("{}.xml", o.dir.display()));
    let Ok(t) = read(&p) else { return s };
    let Ok(d) = parse(&p, &t) else { return s };
    let Some(n) = d.root_element().children().find(|c| c.is_element()) else { return s };
    let pr = child(n, "Properties");
    let word = |k: &str| pr.and_then(|p| child(p, k)).map(|x| words(x, lang)).unwrap_or_default();
    s.note = word("Explanation");
    if s.note.is_empty() { s.note = pr.map(|p| txt(p, "Comment")).unwrap_or_default() }
    fn tips(n: N, before: &str, lang: &str, to: &mut HashMap<String, String>) {
        for c in child(n, "ChildObjects").into_iter().flat_map(|c| c.children()) {
            let Some(p) = child(c, "Properties") else { continue };
            let name = format!("{before}{}", txt(p, "Name").to_lowercase());
            let tip = child(p, "ToolTip").map(|t| words(t, lang)).unwrap_or_default();
            if c.tag_name().name() == "TabularSection" { tips(c, &format!("{name}."), lang, to); if !tip.is_empty() { to.insert(name + ".", tip); } } else if !tip.is_empty() { to.insert(name, tip); }
        }
    }
    tips(n, "", lang, &mut s.tips);
    s
}
/// Named parts with headings: forms, templates. Gives names, titles and the type of a template.
fn parts(dir: &Path, folder: &str, lang: &str) -> Vec<(String, String, String)> {
    let mut f: Vec<PathBuf> = std::fs::read_dir(dir.join(folder)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "xml")).collect();
    f.sort();
    f.iter().filter_map(|p| {
        let t = read(p).ok()?;
        let d = parse(p, &t).ok()?;
        let pr = child(d.root_element().children().find(|c| c.is_element())?, "Properties")?;
        let name = txt(pr, "Name");
        let title = child(pr, "Synonym").map(|s| words(s, lang)).filter(|s| !s.is_empty()).unwrap_or_else(|| crate::ui::label(&name));
        Some((name, title, txt(pr, "TemplateType")))
    }).collect()
}
/// Registers a module writes to, and how: +1 a receipt, -1 an expense, 0 a record, 2 both, 3 a debit or a credit.
fn moves(o: &MetaObj, cfg: &Config) -> Vec<(usize, i8)> {
    let t = read(&o.dir.join("Ext/ObjectModule.bsl")).unwrap_or_default();
    let code: String = t.lines().map(|l| l.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n").to_lowercase();
    let mut v: Vec<(usize, i8)> = vec![];
    for start in ["движения.", "registerrecords."] {
        for (k, _) in code.match_indices(start) {
            let mut p = code[k + start.len()..].split('.');
            let (Some(name), Some(what)) = (p.next(), p.next()) else { continue };
            let Some(r) = o.registers.iter().copied().find(|r| cfg.objects[*r].low == name) else { continue };
            let what: String = what.chars().take_while(|c| c.is_alphanumeric()).collect();
            let how = match what.as_str() { "добавитьприход" | "addreceipt" => 1, "добавитьрасход" | "addexpense" => -1, "добавитьдебет" | "добавитькредит" | "adddebit" | "addcredit" => 3, "добавить" | "add" => 0, _ => continue };
            match v.iter_mut().find(|x| x.0 == r) { Some(x) => if x.1 != how { x.1 = 2 }, None => v.push((r, how)) }
        }
    }
    // a register whose records are made in another module is known by the property only
    for r in &o.registers { if !v.iter().any(|x| x.0 == *r) { v.push((*r, 0)) } }
    v
}
fn name(o: &MetaObj) -> String { if o.synonym.is_empty() { crate::ui::label(&o.name) } else { o.synonym.clone() } }
fn paged(k: Kind) -> bool { matches!(k, Kind::Catalog | Kind::Document | Kind::Accum | Kind::Info | Kind::Ledger | Kind::Calc | Kind::Report | Kind::Processor) }
fn pic(k: Kind) -> &'static str { match k { Kind::Catalog => "folder", Kind::Document => "file-text", Kind::Report => "chart-column", Kind::Processor => "wrench", _ => "boxes" } }

struct Book<'a> { cfg: &'a Config, n: usize, lang: &'a str, paths: HashMap<usize, String>, roles: Vec<String>, rights: Rights, /** Titles given by hand. */ titles: HashMap<usize, String> }
impl Book<'_> {
    fn title(&self, k: usize) -> String { self.titles.get(&k).cloned().unwrap_or_else(|| name(&self.cfg.objects[k])) }
    fn link(&self, k: usize) -> String { let t = name(&self.cfg.objects[k]); match self.paths.get(&k) { Some(p) => a(p, &t), None => esc(&t) } }
    fn ty(&self, t: &Ty) -> String {
        let n = self.n;
        let mut v: Vec<String> = vec![];
        if t.sys.is_none() && t.num.is_some() { v.push(w(n, "t_num").into()) }
        if let Some(l) = t.str { v.push(if l > 0 { format!("{} ({l})", w(n, "t_str")) } else { w(n, "t_str").into() }) }
        if t.date { v.push(w(n, "t_date").into()) }
        if t.boolean { v.push(w(n, "t_bool").into()) }
        if let Some(s) = t.sys { v.push(esc(&crate::ui::label(s))) }
        for r in t.refs.iter().take(6) {
            let o = &self.cfg.objects[*r];
            v.push(if o.kind == Kind::Enum && t.refs.len() == 1 && o.values.len() <= 8 { format!("{}: {}", esc(&name(o)), o.values.iter().map(|x| esc(&if x.1.is_empty() { crate::ui::label(&x.0) } else { x.1.clone() })).collect::<Vec<_>>().join(", ")) } else { self.link(*r) });
        }
        if t.refs.len() > 6 { v.push(format!("+{}", t.refs.len() - 6)) }
        if t.store { v.push(w(n, "t_store").into()) } else if v.is_empty() { v.push(w(n, "t_any").into()) }
        v.join(", ")
    }
    fn fields<'f>(&self, p: &mut Page, f: impl IntoIterator<Item = &'f Field>, tips: &Said, before: &str, own: &HashMap<String, String>) {
        let n = self.n;
        p.table(&[w(n, "field"), w(n, "type"), w(n, "why")], f.into_iter().map(|f| {
            let key = format!("{before}{}", f.low);
            let mut why = own.get(&key).map(|t| text(t)).or_else(|| tips.tips.get(&key).map(|t| esc(t))).unwrap_or_default();
            if f.required { if !why.is_empty() { why += if why.ends_with('.') { " " } else { ". " } } why += &format!("<b>{}</b>", w(n, "must")) }
            let label = f.label();
            let inner = if label.replace(' ', "").eq_ignore_ascii_case(&f.name) || label.to_lowercase() == crate::ui::label(&f.name).to_lowercase() { String::new() } else { format!("<br><span class=\"mu\">{}</span>", esc(&f.name)) };
            vec![format!("{}{inner}", esc(&label)), self.ty(&f.ty), why]
        }).collect::<Vec<_>>());
    }
    fn page(&self, k: usize, own: Option<&md::Page>, writers: &HashMap<usize, Vec<usize>>, crumbs: Vec<(String, Option<String>)>) -> Page {
        let (o, n) = (&self.cfg.objects[k], self.n);
        let mut p = Page::new(&self.paths[&k], Part::Guide, pic(o.kind), self.title(k));
        let about = said(o, self.lang);
        p.crumbs = crumbs;
        if p.title != name(o) { p.also = name(o) }
        p.words = format!("{} {} {}", o.name, name(o), crate::ui::label(&o.name));
        p.lead = own.map(|x| text(&x.lead)).filter(|x| !x.is_empty()).unwrap_or_else(|| esc(&about.note));
        let mut hints = HashMap::new();
        let mut moved = HashMap::new();
        if let Some(x) = own {
            tags(&mut p, x);
            for (a, b) in &x.keys { if let Some(f) = a.strip_prefix("field ") { hints.insert(f.to_lowercase(), b.clone()); } else if let Some(r) = a.strip_prefix("move ") { moved.insert(r.to_lowercase(), b.clone()); } }
            p.html += &x.html;
            p.heads = x.heads.clone();
        } else { p.tag(pic(o.kind), w(n, o.kind.tag()), false); if o.name != p.title { p.tag("", &o.name, false) } }
        let seen = |f: &&Field| if o.kind.register() { f.role == Role::Attr } else { crate::ui::visible(f) };
        if o.kind.register() {
            for (role, key) in [(Role::Dim, "dims"), (Role::Res, "res"), (Role::Attr, "attrs")] { let v: Vec<&Field> = o.fields.iter().filter(|f| f.role == role).collect(); if !v.is_empty() { p.head(key, w(n, key)); self.fields(&mut p, v, &about, "", &hints) } }
            if let Some(v) = writers.get(&k) { p.head("writers", w(n, "writers")); p.html += &format!("<ul>{}</ul>\n", v.iter().map(|d| format!("<li>{}</li>", self.link(*d))).collect::<String>()) }
        } else if o.fields.iter().any(|f| seen(&f)) || !o.tabs.is_empty() {
            p.head("fields", w(n, "fields"));
            self.fields(&mut p, o.fields.iter().filter(seen), &about, "", &hints);
            for t in &o.tabs { self.tab(&mut p, t, &about, &hints) }
        }
        if o.schema { self.schema(&mut p, o) }
        if !o.registers.is_empty() && o.kind == Kind::Document {
            p.head("moves", w(n, "moves"));
            p.table(&[w(n, "register"), w(n, "move")], moves(o, self.cfg).into_iter().map(|(r, how)| vec![self.link(r), moved.get(&self.cfg.objects[r].low).map(|t| text(t)).unwrap_or_else(|| w(n, match how { 1 => "m_in", -1 => "m_out", 2 => "m_both", 3 => "m_dt", _ => "m_new" }).into())]).collect::<Vec<_>>());
        }
        if !o.makes.is_empty() { p.head("makes", w(n, "makes")); p.html += &format!("<ul>{}</ul>\n", o.makes.iter().map(|m| format!("<li>{}</li>", self.link(*m))).collect::<String>()) }
        let forms = parts(&o.dir, "Forms", self.lang);
        let prints: Vec<_> = parts(&o.dir, "Templates", self.lang).into_iter().filter(|t| t.2 == "SpreadsheetDocument").collect();
        for (v, key) in [(prints, "prints"), (forms, "forms")] { if !v.is_empty() { p.head(key, w(n, key)); p.html += &format!("<ul>{}</ul>\n", v.iter().map(|(name, t, _)| format!("<li>{}{}</li>", esc(t), if *name != *t { format!(" <span class=\"mu\">{}</span>", esc(name)) } else { String::new() })).collect::<String>()) } }
        self.allowed(&mut p, o);
        p.html += &format!("<p class=\"mu\">{}</p>\n", w(n, "auto"));
        p
    }
    fn tab(&self, p: &mut Page, t: &Tab, about: &Said, hints: &HashMap<String, String>) {
        p.html += &format!("<h3>{}: {}{}</h3>\n", w(self.n, "table"), esc(&t.label()), if t.required { format!(" <span class=\"mu\">{}</span>", w(self.n, "must").to_lowercase()) } else { String::new() });
        let key = format!("{}.", t.low);
        if let Some(x) = hints.get(&t.low).map(|x| text(x)).or_else(|| about.tips.get(&key).map(|x| esc(x))) { p.html += &format!("<p>{x}</p>\n") }
        self.fields(p, t.fields.iter().filter(|f| f.role != Role::Std), about, &key, hints);
    }
    /// What a report is made of, from its schema of data composition.
    fn schema(&self, p: &mut Page, o: &MetaObj) {
        let n = self.n;
        let mut files: Vec<PathBuf> = std::fs::read_dir(o.dir.join("Templates")).into_iter().flatten().flatten().map(|e| e.path().join("Ext/Template.xml")).filter(|p| p.exists()).collect();
        files.sort();
        for f in files {
            let Ok(t) = read(&f) else { continue };
            if !t.contains("<DataCompositionSchema") { continue }
            let Ok(d) = parse(&f, &t) else { continue };
            let title = |x: N, or: &str| child(x, "title").map(|t| words(t, self.lang)).filter(|t| !t.is_empty()).unwrap_or_else(|| crate::ui::label(&txt(x, or)));
            let top = |t: &'static str| d.root_element().children().filter(move |x| x.tag_name().name() == t);
            let mut seen = HashSet::new();
            let fields: Vec<String> = top("dataSet").flat_map(|s| s.descendants()).filter(|x| x.tag_name().name() == "field" && child(*x, "dataPath").is_some()).chain(top("calculatedField")).map(|x| title(x, "dataPath")).filter(|t| seen.insert(t.clone())).collect();
            let params: Vec<String> = top("parameter").filter(|x| txt(*x, "useRestriction") != "true").map(|x| title(x, "name")).collect();
            let variants: Vec<String> = top("settingsVariant").map(|v| child(v, "presentation").map(|t| if t.children().any(|c| c.is_element()) { words(t, self.lang) } else { t.text().unwrap_or("").into() }).filter(|t| !t.is_empty()).unwrap_or_else(|| crate::ui::label(&txt(v, "name")))).collect();
            for (v, key) in [(params, "r_params"), (fields, "r_fields"), (variants, "r_variants")] { if !v.is_empty() { p.head(key, w(n, key)); p.html += &format!("<ul>{}</ul>\n", v.iter().map(|t| format!("<li>{}</li>", esc(t))).collect::<String>()) } }
            break;
        }
    }
    fn allowed(&self, p: &mut Page, o: &MetaObj) {
        let n = self.n;
        let Some(v) = self.rights.get(&format!("{}.{}", o.kind.tag(), o.name).to_lowercase()) else { return };
        let cols: &[(&str, &[&str])] = match o.kind { Kind::Report | Kind::Processor => &[("r_use", &["Use"])], Kind::Document => &[("r_read", &["Read"]), ("r_write", &["Insert", "Update"]), ("r_post", &["Posting"]), ("r_delete", &["Delete", "InteractiveDelete"])], Kind::Catalog => &[("r_read", &["Read"]), ("r_write", &["Insert", "Update"]), ("r_delete", &["Delete", "InteractiveDelete"])], _ => &[("r_read", &["Read"]), ("r_write", &["Update"])] };
        p.head("rights", w(n, "rights"));
        let head: Vec<&str> = std::iter::once(w(n, "role")).chain(cols.iter().map(|c| w(n, c.0))).collect();
        let mark = |yes: bool| format!("{}<span class=\"vh\">{}</span>", icon(if yes { "check" } else { "minus" }), w(n, if yes { "can" } else { "cannot" }));
        p.table(&head, v.iter().map(|(r, set, rows)| std::iter::once(format!("{}{}", esc(&self.roles[*r]), if *rows { format!("<br><span class=\"mu\">{}</span>", w(n, "rows")) } else { String::new() })).chain(cols.iter().map(|c| mark(c.1.iter().any(|x| set.contains(*x))))).collect()).collect::<Vec<_>>());
    }
}
/// `tags: user Продавец | clock 3 минуты`
fn tags(p: &mut Page, x: &md::Page) { for t in x.key("tags").unwrap_or("").split('|') { if let Some((i, t)) = t.trim().split_once(' ') { p.tag(i, t, false) } } }
fn heads(p: &md::Page) -> String { p.heads.iter().map(|h| h.1.as_str()).collect::<Vec<_>>().join(" ") }
/// All objects of a section with those of its parts.
fn items(s: &crate::sections::Subsystem, v: &mut Vec<usize>) { for k in s.items.iter().chain(&s.hidden) { if !v.contains(k) { v.push(*k) } } for p in &s.parts { items(p, v) } }

pub(crate) fn write(s: &mut Site, n: usize, all: &[(String, PathBuf, &Path)], files: &mut Vec<(String, Vec<u8>)>) -> Result<Vec<Known>, String> {
    let lang = LANGS.iter().find(|l| l.1 == n).unwrap().0;
    let mut known = vec![];
    for (id, root, given) in all { known.push(one(s, n, lang, id, root, given, files)?) }
    if !known.is_empty() {
        let mut p = Page::new("guide/index.html", Part::Guide, "book-open", w(n, "guide"));
        p.wide = true;
        p.html = format!("<div class=\"hm\"><h1>{}</h1><p class=\"ld\">{}</p>{}</div>", w(n, "guide"), w(n, "guide_ld"), cards(&known, n));
        s.pages.push(p);
    }
    Ok(known)
}
pub(crate) fn cards(known: &[Known], n: usize) -> String {
    let mut h = String::from("<div class=\"gr cf\">");
    for k in known { h += &super::card(Some(&k.path), &k.icon, &k.title, w(n, "ready")) }
    // our own plans are told beside our own configuration only
    if known.iter().any(|k| k.id == "savdo") { for (i, key) in [("calculator", "p_acc"), ("factory", "p_prod"), ("users", "p_hr")] { h += &super::card(None, i, w(n, key), w(n, "planned")) } }
    h + "</div>"
}
fn one(s: &mut Site, n: usize, lang: &str, id: &str, root: &Path, given: &Path, files: &mut Vec<(String, Vec<u8>)>) -> Result<Known, String> {
    let cfg = crate::meta::load_in(root, lang)?;
    let dir = beside(given, id);
    let hand = texts(dir.as_deref(), lang);
    let base = format!("guide/{id}");
    // the order of names decides, so every language has the same paths
    let mut taken = HashSet::new();
    let mut paths = HashMap::new();
    for (k, o) in cfg.objects.iter().enumerate().filter(|x| paged(x.1.kind)) {
        let mut f = format!("{}-{}", o.kind.tag().to_lowercase(), slug(&o.name).to_lowercase());
        while !taken.insert(f.clone()) { f.push('_') }
        paths.insert(k, format!("{base}/{f}.html"));
    }
    let of = |t: &str| -> Option<usize> {
        let (tag, name) = match t.split_once('.') { Some((a, b)) => (Some(a), b), None => (None, t) };
        [Kind::Document, Kind::Catalog, Kind::Report, Kind::Processor, Kind::Accum, Kind::Info, Kind::Ledger, Kind::Calc].into_iter().filter(|k| tag.is_none_or(|t| k.tag() == t || k.ru() == t)).find_map(|k| cfg.find(k, &name.to_lowercase()))
    };
    // links of texts: `obj:Реализация`, `page:start`
    let lead_to = |t: &str| if let Some(x) = t.strip_prefix("obj:") { of(x).map(|k| format!("~/{}", paths[&k])) } else if let Some(x) = t.strip_prefix("page:") { Some(format!("~/{base}/{}.html", slug(x).to_lowercase())) } else { links(t) };
    let mut index = None;
    let mut own: HashMap<usize, (md::Page, &Text)> = HashMap::new();
    let mut alone: Vec<(md::Page, &Text)> = vec![];
    for t in &hand {
        let mut m = md::read(&t.own, 1, &lead_to, &labels(n));
        m.lead = md_links(&m.lead, &lead_to);
        for f in &m.pictures {
            let to = format!("{lang}/{base}/{f}");
            if !files.iter().any(|x| x.0 == to) { let at = t.file.with_file_name(f); files.push((to, std::fs::read(&at).map_err(|e| format!("{}: {e}", at.display()))?)) }
        }
        if t.name == "index" { index = Some((m, t)) } else if let Some(k) = of(&t.name) { own.insert(k, (m, t)); } else { alone.push((m, t)) }
    }
    let (names, rights) = roles(root, lang)?;
    let mut b = Book { cfg: &cfg, n, lang, paths, roles: names, rights, titles: own.iter().filter(|x| !x.1.0.title.is_empty()).map(|x| (*x.0, x.1.0.title.clone())).collect() };
    let title = index.as_ref().map(|x| x.0.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| conf_title(root, lang).unwrap_or_else(|| id.into()));
    let source = |t: &Text| matches!(id, "savdo" | "biznes").then(|| format!("docs/site/{id}/{}", t.file.file_name().unwrap_or_default().to_string_lossy()));
    let home = (title.clone(), Some(format!("{base}/index.html")));
    let mut writers: HashMap<usize, Vec<usize>> = HashMap::new();
    for (k, o) in cfg.objects.iter().enumerate().filter(|x| x.1.kind == Kind::Document) { for r in &o.registers { writers.entry(*r).or_default().push(k) } }

    // what people read first, in the order it is given
    let mut howto: Vec<(i64, String, String, String)> = vec![];
    let order = |m: &md::Page| m.key("order").and_then(|x| x.parse().ok()).unwrap_or(1000);
    for (m, t) in &alone {
        let mut p = Page::new(format!("{base}/{}.html", slug(&t.name).to_lowercase()), Part::Guide, m.key("icon").unwrap_or("book-open"), if m.title.is_empty() { t.name.clone() } else { m.title.clone() });
        p.crumbs = vec![home.clone()];
        tags(&mut p, m);
        p.lead = text(&m.lead); p.html = m.html.clone(); p.heads = m.heads.clone(); p.words = heads(m); p.source = source(t);
        howto.push((order(m), p.icon.clone(), p.title.clone(), p.path.clone()));
        s.pages.push(p);
    }
    for (k, (m, _)) in &own { howto.push((order(m), m.key("icon").unwrap_or("book-open").into(), b.title(*k), b.paths[k].clone())) }
    howto.sort();
    let first = howto.iter().find(|x| x.3.contains("realizatsiya")).or(howto.first()).map(|x| x.3.clone());
    let mut groups = vec![Group { title: title.clone(), path: Some(format!("{base}/index.html")), links: howto.iter().map(|x| (x.1.clone(), x.2.clone(), x.3.clone())).collect() }];

    let mut place: HashMap<usize, Vec<(String, Option<String>)>> = HashMap::new();
    let mut sections: Vec<(String, String, Vec<usize>)> = vec![];
    for sub in &cfg.subsystems {
        let mut v = vec![];
        items(sub, &mut v);
        v.retain(|k| b.paths.contains_key(k));
        if v.is_empty() { continue }
        let mut f = format!("section-{}", slug(&sub.name).to_lowercase());
        while !taken.insert(f.clone()) { f.push('_') }
        sections.push((sub.title.clone(), format!("{base}/{f}.html"), v));
    }
    let inside: HashSet<usize> = sections.iter().flat_map(|x| x.2.iter().copied()).collect();
    let mut rest: Vec<usize> = b.paths.keys().copied().filter(|k| !inside.contains(k)).collect();
    rest.sort_by_key(|k| (Kind::ALL.iter().position(|x| *x == cfg.objects[*k].kind), cfg.objects[*k].low.clone()));
    if !rest.is_empty() { sections.push((w(n, "others").into(), format!("{base}/others.html"), rest)) }
    let mut tables = vec![];
    for (t, path, v) in &sections {
        let mut p = Page::new(path, Part::Guide, "layers", t.clone());
        p.crumbs = vec![home.clone()];
        let rows: Vec<Vec<String>> = v.iter().map(|k| { let o = &cfg.objects[*k]; vec![a(&b.paths[k], &b.title(*k)), w(n, o.kind.tag()).into(), own.get(k).map(|x| md::plain(&x.0.lead)).filter(|x| !x.is_empty()).map(|x| esc(&x)).unwrap_or_else(|| esc(&said(o, lang).note))] }).collect();
        // nobody has written what they are for: no empty column
        if rows.iter().all(|r| r[2].is_empty()) { p.table(&[w(n, "name"), w(n, "type")], rows.into_iter().map(|mut r| { r.pop(); r })) } else { p.table(&[w(n, "name"), w(n, "type"), w(n, "note")], rows) }
        tables.push((t.clone(), path.clone(), p.html.clone()));
        s.pages.push(p);
        let mut g = Group { title: t.clone(), path: Some(path.clone()), links: vec![] };
        for k in v { if !place.contains_key(k) { place.insert(*k, vec![home.clone(), (t.clone(), Some(path.clone()))]); if !own.contains_key(k) { g.links.push((pic(cfg.objects[*k].kind).into(), b.title(*k), b.paths[k].clone())) } } }
        groups.push(g);
    }
    let mut p = Page::new(format!("{base}/index.html"), Part::Guide, "book-open", title.clone());
    p.crumbs = vec![(w(n, "guide").into(), Some("guide/index.html".into()))];
    if let Some((m, t)) = &index { p.lead = text(&m.lead); p.html = m.html.clone(); p.heads = m.heads.clone(); p.source = source(t); tags(&mut p, m) }
    if !howto.is_empty() { p.head("howto", w(n, "howto")); p.html += "<ul class=\"ho\">"; for x in &howto { p.html += &format!("<li>{}{}</li>", icon(&x.1), a(&x.3, &x.2)) } p.html += "</ul>\n" }
    for (k, (t, path, h)) in tables.iter().enumerate() { let id = format!("section{}", k + 1); p.html += &format!("<h2 id=\"{id}\"><a href=\"~/{path}\">{}</a></h2>\n{h}", esc(t)); p.heads.push((id, t.clone())) }
    if !b.roles.is_empty() { p.head("roles", w(n, "roles")); p.html += &format!("<ul>{}</ul>\n", b.roles.iter().map(|r| format!("<li>{}</li>", esc(r))).collect::<String>()) }
    s.pages.push(p);
    let mut order: Vec<usize> = b.paths.keys().copied().collect();
    order.sort();
    for k in &order {
        let x = own.get(k);
        let mut p = b.page(*k, x.map(|x| &x.0), &writers, place.remove(k).unwrap_or_else(|| vec![home.clone()]));
        p.source = x.and_then(|x| source(x.1));
        s.pages.push(p);
    }
    s.nav.push((id.into(), groups));
    let objects = b.paths.len();
    b.paths.clear();
    Ok(Known { title, icon: index.as_ref().and_then(|x| x.0.key("icon")).unwrap_or("database").into(), path: format!("{base}/index.html"), first, objects, id: id.into() })
}
/// Links of a first paragraph as links of the site: it is written where the names of objects are not known.
fn md_links(t: &str, to: &dyn Fn(&str) -> Option<String>) -> String {
    let mut o = t.to_string();
    for key in ["obj:", "page:"] { while let Some(k) = o.find(&format!("]({key}")) { let Some(e) = o[k..].find(')') else { break }; let new = to(&o[k + 2..k + e]).map(|x| x.replacen("~/", "/", 1)).unwrap_or_default(); o.replace_range(k + 2..k + e, &new) } }
    o
}
fn conf_title(root: &Path, lang: &str) -> Option<String> {
    let p = root.join("Configuration.xml");
    let t = read(&p).ok()?;
    let d = parse(&p, &t).ok()?;
    let pr = child(d.root_element().children().find(|c| c.is_element())?, "Properties")?;
    Some(child(pr, "Synonym").map(|s| words(s, lang)).filter(|s| !s.is_empty()).unwrap_or_else(|| crate::ui::label(&txt(pr, "Name"))))
}
