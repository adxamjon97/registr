//! `registr docs`: a documentation site of plain files: the reference of the language, guides of configurations, installation, news. It needs no server and asks nothing of the network.
//! `refs.rs` holds the reference as data, `md.rs` reads texts, `guide.rs` describes configurations; `words.txt` has the words of the pages, `site.css` and `site.js` are copied as they are.
pub mod refs;
pub mod rules;
pub mod solutions;
pub mod md;
mod book;
mod guide;
use md::{esc, inline, plain, Labels};
use refs::{Entry, Like, Three, What};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::LazyLock;

/// Folders of the languages and their place in a `Three`.
pub const LANGS: [(&str, usize); 3] = [("uz", 1), ("ru", 0), ("en", 2)];
pub const SOURCE: &str = "https://github.com/adxamjon97/registr";
static WORDS: LazyLock<HashMap<&str, Three>> = LazyLock::new(|| include_str!("docs/words.txt").lines().filter(|l| !l.starts_with('#') && !l.is_empty()).map(|l| { let c: Vec<&str> = l.split('|').collect(); (c[0], [c[1], c[2], c[3]]) }).collect());
static ICONS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| include_str!("docs/icons.txt").lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('\t')).collect());
pub(crate) fn icon(name: &str) -> String { format!("<svg class=\"i\" aria-hidden=\"true\"><use href=\"#i-{name}\"/></svg>") }
/// A text of the site in the language `n`.
pub(crate) fn w(n: usize, key: &str) -> &'static str { WORDS.get(key).unwrap_or_else(|| panic!("words.txt: {key}"))[n] }
/// A name for a file: Latin letters, digits and `-`.
pub fn slug(t: &str) -> String {
    let mut o = String::new();
    for c in t.chars() {
        let low = c.to_lowercase().next().unwrap_or(c);
        let s = match low { 'а' => "a", 'б' => "b", 'в' => "v", 'г' => "g", 'д' => "d", 'е' | 'ё' | 'э' => "e", 'ж' => "zh", 'з' => "z", 'и' => "i", 'ы' | 'й' => "y", 'к' => "k", 'л' => "l", 'м' => "m", 'н' => "n", 'о' => "o", 'п' => "p", 'р' => "r", 'с' => "s", 'т' => "t", 'у' => "u", 'ф' => "f", 'х' => "x", 'ц' => "ts", 'ч' | 'ç' => "ch", 'ш' | 'ş' => "sh", 'щ' => "sch", 'ъ' | 'ь' => "", 'ю' => "yu", 'я' => "ya", 'ў' | 'ö' => "o", 'ғ' | 'ğ' => "g", 'қ' => "q", 'ҳ' => "h",
            _ if c.is_ascii_alphanumeric() => { o.push(c); continue } _ => { if !o.is_empty() && !o.ends_with('-') { o.push('-') } continue } };
        if c == low { o += s } else { let mut x = s.chars(); if let Some(f) = x.next() { o.extend(f.to_uppercase()); o += x.as_str() } }
    }
    let o = o.trim_end_matches('-').to_string();
    if o.is_empty() { "x".into() } else { o }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Part { Home, Ref, Developer, Guide, Standards, Solutions, Install, More }
/// A page of one language. Links inside of `html` start with `~/`: the root of the language.
pub(crate) struct Page { pub path: String, pub part: Part, pub icon: String, pub title: String, /** After the name in the heading of the browser. */ pub also: String, pub crumbs: Vec<(String, Option<String>)>, pub lead: String, pub tags: String, pub html: String, pub heads: Vec<(String, String)>, /** A file to mend it. */ pub source: Option<String>, /** Words the search finds it by, too. */ pub words: String, /** More answers of the search: title, text, place in the page. */ pub inside: Vec<(String, String, String)>, /** The home page and others without the panel. */ pub wide: bool }
impl Page {
    pub fn new(path: impl Into<String>, part: Part, icon: &str, title: impl Into<String>) -> Page { Page { path: path.into(), part, icon: icon.into(), title: title.into(), also: String::new(), crumbs: vec![], lead: String::new(), tags: String::new(), html: String::new(), heads: vec![], source: None, words: String::new(), inside: vec![], wide: false } }
    /// A heading with an id that is the same in every language.
    pub fn head(&mut self, id: &str, text: &str) { self.html += &format!("<h2 id=\"{id}\">{}</h2>\n", esc(text)); self.heads.push((id.into(), text.into())) }
    pub fn table(&mut self, head: &[&str], rows: impl IntoIterator<Item = Vec<String>>) {
        self.html += "<table><thead><tr>";
        for h in head { self.html += &format!("<th scope=\"col\">{}</th>", esc(h)) }
        self.html += "</tr></thead><tbody>";
        for r in rows { self.html += "<tr>"; for c in r { self.html += &format!("<td>{c}</td>") } self.html += "</tr>" }
        self.html += "</tbody></table>\n";
    }
    pub fn tag(&mut self, pic: &str, text: &str, ok: bool) { self.tags += &format!("<span{}>{}{}</span>", if ok { " class=\"ok\"" } else { "" }, if pic.is_empty() { String::new() } else { icon(pic) }, esc(text)) }
}
/// A heading of the panel on the left with its lines: icon, title, path.
#[derive(Clone, Default)]
pub(crate) struct Group { pub title: String, pub path: Option<String>, pub links: Vec<(String, String, String)> }
/// Everything of one language.
#[derive(Default)]
pub(crate) struct Site { pub pages: Vec<Page>, /** The panel of each part, or of each configuration. */ pub nav: Vec<(String, Vec<Group>)> }

/// What was built.
#[derive(Debug, Default)]
pub struct Built { pub pages: usize, pub files: usize, pub bytes: u64, /** Objects of configurations that have a page. */ pub objects: usize }

/// Paths of the reference by both names.
static PLACES: LazyLock<HashMap<&str, String>> = LazyLock::new(|| {
    let (mut taken, mut o) = (HashSet::new(), HashMap::new());
    for g in refs::ALL.iter() { taken.insert(slug(g.id).to_lowercase()); }
    taken.insert("index".into());
    for (_, e) in refs::entries() {
        let mut s = slug(e.en);
        while !taken.insert(s.to_lowercase()) { s.push('_') }
        o.insert(e.ru, format!("ref/{s}.html"));
    }
    o
});
/// Where the texts of links lead: `~/` is the root of the language.
pub(crate) fn links(to: &str) -> Option<String> {
    if let Some(n) = to.strip_prefix("ref:") { return PLACES.get(n).map(|p| format!("~/{p}")) }
    if to.starts_with("https://") || to.starts_with('#') { return Some(to.into()) }
    if let Some(p) = to.strip_prefix('/') { return Some(format!("~/{p}")) }
    let f = to.trim_start_matches("../");
    if f.contains(':') || f.is_empty() { return None }
    if f == "CHANGELOG.md" { return Some("~/news.html".into()) }
    if f.starts_with("ornatish") { return Some("~/install/index.html".into()) }
    Some(format!("{SOURCE}/blob/main/{}{f}", if to.starts_with("../") { "" } else { "docs/" }))
}
pub(crate) fn labels(n: usize) -> Labels<'static> { Labels { copy: w(n, "copy"), result: w(n, "answer") } }
pub(crate) fn text(t: &str) -> String { inline(t, &links) }
pub(crate) fn a(path: &str, t: &str) -> String { format!("<a href=\"~/{}\">{}</a>", esc(path), esc(t)) }

fn name_of(e: &Entry, n: usize) -> String { if n == 2 && e.what == What::Topic { e.en.into() } else { e.ru.into() } }
fn like(e: &Entry, n: usize) -> &'static str { w(n, match e.like { Like::Same => "same", Like::Differs => "differs", Like::Ours => "ours" }) }
fn reference(s: &mut Site, n: usize) {
    let part = w(n, "ref");
    let mut index = Page::new("ref/index.html", Part::Ref, "braces", part);
    index.lead = w(n, "ref_ld").into();
    let mut nav = vec![];
    let mut all = vec![];
    for g in refs::ALL.iter() {
        let at = format!("ref/{}.html", slug(g.id));
        nav.push(Group { title: g.title[n].into(), path: Some(at.clone()), links: g.entries.iter().map(|e| (g.icon.into(), name_of(e, n), PLACES[e.ru].clone())).collect() });
        let mut p = Page::new(&at, Part::Ref, g.icon, g.title[n]);
        p.crumbs = vec![(part.into(), Some("ref/index.html".into()))];
        p.words = g.title.join(" ");
        p.table(&[w(n, "name"), w(n, "note")], g.entries.iter().map(|e| vec![format!("{}<br><span class=\"mu\">{}</span>", a(&PLACES[e.ru], &name_of(e, n)), esc(if n == 2 && e.what == What::Topic { e.ru } else { e.en })), text(e.text[n])]));
        index.head(g.id, g.title[n]);
        index.html += &format!("<p class=\"nm\">{}</p>\n", g.entries.iter().map(|e| a(&PLACES[e.ru], &name_of(e, n))).collect::<Vec<_>>().join(", "));
        s.pages.push(p);
        for e in &g.entries { all.push(entry(g, e, n)) }
    }
    s.pages.push(index);
    s.pages.extend(all);
    s.nav.push(("ref".into(), nav));
}
fn entry(g: &refs::Group, e: &Entry, n: usize) -> Page {
    let mut p = Page::new(&PLACES[e.ru], Part::Ref, g.icon, name_of(e, n));
    let other = if p.title == e.ru { e.en } else { e.ru };
    if other != p.title { p.also = other.into() }
    p.crumbs = vec![(w(n, "ref").into(), Some("ref/index.html".into())), (g.title[n].into(), Some(format!("ref/{}.html", slug(g.id))))];
    p.lead = text(e.text[n]);
    p.words = format!("{} {}", e.text.join(" "), g.title.join(" "));
    p.source = Some("src/docs/ref.txt".into());
    p.tag(match e.like { Like::Same => "circle-check", Like::Differs => "git-compare", Like::Ours => "sparkles" }, like(e, n), true);
    if !p.also.is_empty() { p.tag("", &p.also.clone(), false) }
    if e.what != What::Topic { p.tag(if e.window { "app-window" } else { "" }, w(n, if e.window { "window" } else { "both" }), false) }
    let args = e.params.iter().map(|x| x.name).collect::<Vec<_>>().join(", ");
    match e.what {
        What::Function => p.html += &md::code(&format!("{}({args})", e.ru), "bsl!", None, &labels(n)),
        What::Object if e.made.is_empty() || !e.params.is_empty() => p.html += &md::code(&if args.is_empty() { format!("Новый {}", e.ru) } else { format!("Новый {}({args})", e.ru) }, "bsl", None, &labels(n)),
        _ => {}
    }
    if !e.params.is_empty() {
        p.head("params", w(n, "params"));
        p.table(&[w(n, "name"), w(n, "type"), w(n, "note")], e.params.iter().map(|x| vec![format!("<code>{}</code>{}", esc(x.name), if x.free { format!("<br><span class=\"mu\">{}</span>", w(n, "free")) } else { String::new() }), types(x.ty, e), text(x.text[n])]));
    }
    if let Some((ty, t)) = &e.result { p.head("result", w(n, "result")); p.html += &format!("<p><code>{}</code>: {}</p>\n", types(ty, e), text(t[n])) }
    for (k, x) in e.examples.iter().enumerate() {
        if k == 0 { p.head("example", w(n, "example")) }
        p.html += &md::code(&format!("// {}\n{}", x.note[n], x.code), "bsl", Some(x.says.join("\n").as_str()).filter(|s| !s.is_empty()), &labels(n));
        let has = |t: &[&str]| t.iter().any(|t| x.code.contains(t));
        for (yes, key) in [(has(&["example.ru", "192.0.2."]), "example_net"), (has(&["Справочник", "Документ.", "Документы.", "Регистр", "&Товар"]) && !has(&["example.ru"]), "example_base"), (has(&["МойМодуль"]), "example_module")] { if yes { p.html += &format!("<p class=\"mu\">{}</p>\n", text(w(n, key))) } }
    }
    for t in &e.tips { p.html += &format!("<div class=\"nt g\">{}<div>{}</div></div>\n", icon("lightbulb"), text(t[n])) }
    if !e.members.is_empty() {
        p.head("members", w(n, "members"));
        p.html += &format!("<table><thead><tr><th scope=\"col\">{}</th><th scope=\"col\">{}</th><th scope=\"col\">{}</th></tr></thead><tbody>", w(n, "name"), w(n, "type"), w(n, "note"));
        let mut seen = HashSet::new();
        for m in &e.members {
            let mut id = format!("m-{}", slug(m.en));
            while !seen.insert(id.clone()) { id.push('_') }
            p.html += &format!("<tr id=\"{id}\"><td><code>{}</code><br><span class=\"mu\">{}</span></td><td>{}</td><td>{}</td></tr>", esc(&match m.args { Some(a) => format!("{}({a})", m.name), None => m.name.into() }), esc(m.en), types(m.ty, e), text(m.text[n]));
            p.inside.push((format!("{}.{} / {}.{}", e.ru, m.name, e.en, m.en), plain(m.text[n]), id));
        }
        p.html += "</tbody></table>\n";
    }
    if !e.diffs.is_empty() { p.head("diff", w(n, "diff")); for t in &e.diffs { p.html += &format!("<div class=\"nt\">{}<div>{}</div></div>\n", icon("git-compare"), text(t[n])) } }
    if !e.near.is_empty() { p.head("near", w(n, "near")); p.html += &format!("<p>{}</p>\n", e.near.iter().map(|x| PLACES.get(x).map_or_else(|| format!("<code>{}</code>", esc(x)), |p| a(p, x))).collect::<Vec<_>>().join(", ")) }
    p
}
/// Names of types with links to those that have a page.
fn types(t: &str, of: &Entry) -> String { t.split(", ").map(|x| match PLACES.get(x).filter(|_| x != of.ru) { Some(p) if refs::find(x).is_some_and(|e| e.what == What::Object) => a(p, x), _ => esc(x) }).collect::<Vec<_>>().join(", ") }

const INSTALL: [&str; 3] = [include_str!("../docs/ornatish.ru.md"), include_str!("../docs/ornatish.md"), include_str!("../docs/site/ornatish.en.md")];
/// What the short Russian text leaves out.
const INSTALL_MORE: &str = include_str!("../docs/site/ornatish.ru.md");
const INSTALL_FILES: [&str; 3] = ["docs/ornatish.ru.md", "docs/ornatish.md", "docs/site/ornatish.en.md"];
/// Pages of the installation: name of the file, icon, server, how its heading begins.
const STEPS: [(&str, &str, bool, &[&str]); 10] = [
    ("desktop", "monitor", false, &["Iş joyi", "Рабочее место", "A workplace"]), ("linux", "terminal", false, &["Linux", "Сервер на Linux"]), ("container", "container", false, &["Konteyner", "Контейнер", "Container"]), ("windows", "app-window", false, &["Windows"]),
    ("nginx", "globe", true, &["Nginx", "nginx"]), ("backup", "archive", true, &["Zaxira", "Копии", "Copies"]), ("update", "refresh-cw", true, &["Yangilaş", "Обновление", "Update"]), ("variables", "settings", true, &["Özgaruvçi", "Переменные", "Variables"]), ("trouble", "life-buoy", true, &["Işlamasa", "Если не", "When it"]), ("release", "package", true, &["Reliz", "Выпуск", "Releases"]),
];
/// Parts of a text by its headings `##`; what stands before the first one has no name.
fn split(t: &str) -> Vec<(String, String)> {
    let mut v = vec![(String::new(), String::new())];
    let mut code = false;
    for l in t.lines() {
        if l.starts_with("```") { code = !code }
        match l.strip_prefix("## ").filter(|_| !code) {
            Some(h) => v.push((h.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.').trim().into(), String::new())),
            None => { let x = v.last_mut().unwrap(); x.1 += l; x.1.push('\n') }
        }
    }
    v
}
fn install(s: &mut Site, n: usize) {
    let own = |t: &str| if n == 1 { t.replace('İ', "I") } else { t.to_string() };
    let mut parts = split(&own(INSTALL[n]));
    let more = if n == 0 { split(INSTALL_MORE).split_off(1) } else { vec![] };
    let from_more = parts.len();
    parts.extend(more);
    let part = w(n, "adm");
    let mut groups = [Group { title: part.into(), ..Default::default() }, Group { title: "Server".into(), ..Default::default() }];
    if n == 0 { groups[1].title = "Сервер".into() }
    let mut index = Page::new("install/index.html", Part::Install, "server", w(n, "c_adm_t"));
    index.lead = w(n, "adm_ld").into();
    // the line of languages of the file is not for a page
    let intro: String = parts[0].1.lines().filter(|l| !(l.starts_with('[') && l.ends_with("md)"))).collect::<Vec<_>>().join("\n");
    let intro = md::read(&intro, 1, &links, &labels(n));
    index.html = format!("<p>{}</p>\n{}", text(&intro.lead), intro.html);
    let mut rows = vec![];
    for (file, pic, server, names) in STEPS {
        let Some(k) = parts.iter().position(|p| names.iter().any(|x| p.0.starts_with(x))) else { continue };
        let (title, body) = &parts[k];
        let r = md::read(body, 1, &links, &labels(n));
        let mut p = Page::new(format!("install/{file}.html"), Part::Install, pic, title.clone());
        p.crumbs = vec![(part.into(), Some("install/index.html".into()))];
        p.words = format!("{} {}", r.heads.iter().map(|h| h.1.as_str()).collect::<Vec<_>>().join(" "), names.join(" "));
        p.lead = text(&r.lead);
        p.html = r.html; p.heads = r.heads;
        p.source = Some(if k >= from_more { "docs/site/ornatish.ru.md" } else { INSTALL_FILES[n] }.into());
        rows.push(vec![a(&p.path, title), p.lead.clone()]);
        groups[server as usize].links.push((pic.into(), title.clone(), p.path.clone()));
        s.pages.push(p);
    }
    index.table(&[w(n, "name"), w(n, "note")], rows);
    s.pages.push(index);
    s.nav.push(("install".into(), groups.into()));
}

const DEVELOPER: [&str; 3] = [include_str!("../docs/site/dasturchi.ru.md"), include_str!("../docs/site/dasturchi.uz.md"), include_str!("../docs/site/dasturchi.en.md")];
/// Chapters of the guide of a developer in the order of the text: name of the file and icon.
const CHAPTERS: [(&str, &str); 9] = [("start", "play"), ("objects", "boxes"), ("posting", "layers"), ("queries", "database"), ("forms", "app-window"), ("rights", "key-round"), ("tests", "circle-check"), ("team", "git-compare"), ("ai", "bot")];
fn developer(site: &mut Site, lang: usize) {
    let code = LANGS.iter().find(|known| known.1 == lang).unwrap().0;
    let parts = split(DEVELOPER[lang]);
    let mut index = Page::new("dev/index.html", Part::Developer, "code", w(lang, "dev"));
    index.lead = text(parts[0].1.trim());
    index.words = LANGS.iter().map(|(_, other)| w(*other, "dev")).collect::<Vec<_>>().join(" ");
    let (mut rows, mut group) = (vec![], Group { title: w(lang, "dev").into(), ..Default::default() });
    for ((file, pic), (title, body)) in CHAPTERS.iter().zip(&parts[1..]) {
        let read = md::read(&body.replace("\n### ", "\n## "), 1, &links, &labels(lang));
        let mut page = Page::new(format!("dev/{file}.html"), Part::Developer, pic, title.clone());
        page.crumbs = vec![(w(lang, "dev").into(), Some("dev/index.html".into()))];
        page.words = read.heads.iter().map(|head| head.1.as_str()).collect::<Vec<_>>().join(" ");
        page.lead = text(&read.lead);
        page.html = read.html;
        page.heads = read.heads;
        page.source = Some(format!("docs/site/dasturchi.{code}.md"));
        rows.push(vec![a(&page.path, title), page.lead.clone()]);
        group.links.push(((*pic).into(), title.clone(), page.path.clone()));
        site.pages.push(page);
    }
    index.table(&[w(lang, "name"), w(lang, "note")], rows);
    site.pages.push(index);
    site.nav.push(("dev".into(), vec![group]));
}

const DIFF: [&str; 3] = [include_str!("../docs/site/farqlar.ru.md"), include_str!("../docs/site/farqlar.uz.md"), include_str!("../docs/site/farqlar.en.md")];
const INTEGRATION: [&str; 3] = [include_str!("../docs/site/integratsiya.ru.md"), include_str!("../docs/site/integratsiya.uz.md"), include_str!("../docs/site/integratsiya.en.md")];
const MORE: [(&str, &str, &str); 3] = [("diff.html", "git-compare", "diff"), ("integration.html", "puzzle", "integr"), ("news.html", "history", "news")];
fn more(s: &mut Site, n: usize) {
    let code = LANGS.iter().find(|l| l.1 == n).unwrap().0;
    for (path, pic, key) in MORE {
        let mut p = Page::new(path, Part::More, pic, w(n, key));
        let (t, file) = match key { "diff" => (DIFF[n].to_string(), format!("docs/site/farqlar.{code}.md")), "integr" => (INTEGRATION[n].to_string(), format!("docs/site/integratsiya.{code}.md")), _ => (include_str!("../CHANGELOG.md").split_once("\n## ").map(|x| format!("## {}", x.1)).unwrap_or_default(), "CHANGELOG.md".into()) };
        let r = md::read(&t, 1, &links, &labels(n));
        p.lead = if key == "news" { w(n, "news_ld").into() } else { text(&r.lead) };
        p.words = format!("{} {}", WORDS[key].join(" "), r.heads.iter().map(|h| h.1.as_str()).collect::<Vec<_>>().join(" "));
        p.html = r.html; p.heads = r.heads; p.source = Some(file);
        if key == "diff" {
            p.head("functions", w(n, "diff_h"));
            p.table(&[w(n, "name"), w(n, "what")], refs::entries().filter(|x| x.1.like != Like::Same || !x.1.diffs.is_empty()).map(|(_, e)| vec![a(&PLACES[e.ru], &name_of(e, n)), if e.diffs.is_empty() { format!("{}: {}", like(e, n), text(e.text[n])) } else { e.diffs.iter().map(|d| text(d[n])).collect::<Vec<_>>().join(" ") }]));
        }
        s.pages.push(p);
    }
    s.nav.push(("more".into(), vec![Group { title: w(n, "more").into(), path: None, links: MORE.iter().map(|m| (m.1.into(), w(n, m.2).into(), m.0.into())).collect() }]));
}
fn card(path: Option<&str>, pic: &str, title: &str, note: &str) -> String {
    let body = format!("{}<b>{}</b><span>{}</span>", icon(pic), esc(title), esc(note));
    match path { Some(p) => format!("<a class=\"cdx\" href=\"~/{p}\">{body}</a>"), None => format!("<div class=\"cdx\">{body}</div>") }
}
fn home(s: &mut Site, n: usize, guides: &[guide::Known]) {
    let mut p = Page::new("index.html", Part::Home, "book-open", w(n, "docs"));
    p.wide = true;
    let sale = guides.iter().find_map(|g| g.first.clone());
    let mut h = format!("<div class=\"hm\"><h1>{}</h1><p class=\"ld\">{}</p><button class=\"fd\" data-s>{}{}<kbd>Ctrl K</kbd></button><div class=\"qq\">", w(n, "home_h"), w(n, "home_ld"), icon("search"), w(n, "home_ex"));
    if let Some(x) = &sale { h += &a(x, w(n, "q_sale")) }
    h += &a(&book::path("S-1"), w(n, "q_loop"));
    h += &(a(&PLACES["СтрНайти"], "СтрНайти") + &a("install/linux.html", w(n, "q_srv")));
    h += "</div><div class=\"gr\">";
    h += &card(Some("ref/index.html"), "braces", w(n, "ref"), w(n, "c_ref"));
    if !guides.is_empty() { h += &card(Some("guide/index.html"), "book-open", w(n, "guide"), w(n, "c_guide")) }
    h += &card(Some("dev/index.html"), "code", w(n, "dev"), w(n, "c_dev"));
    h += &card(Some("standards/index.html"), "circle-check", w(n, "std"), w(n, "c_std"));
    h += &card(Some("solutions/index.html"), "lightbulb", w(n, "c_how_t"), w(n, "c_how"));
    h += &card(Some("install/index.html"), "server", w(n, "c_adm_t"), w(n, "c_adm"));
    h += &format!("</div><h2>{}</h2><div class=\"gr\">", w(n, "also"));
    for (m, c) in MORE.iter().zip(["c_diff", "c_integr", "c_news"]) { h += &card(Some(m.0), m.1, w(n, m.2), w(n, c)) }
    h += "</div>";
    if !guides.is_empty() { h += &format!("<h2>{}</h2>{}", w(n, "guide"), guide::cards(guides, n)) }
    p.html = h + "</div>";
    s.pages.push(p);
}

const CSS: &str = include_str!("docs/site.css");
const JS: &str = include_str!("docs/site.js");
const LOGO: &str = "<svg viewBox=\"0 0 64 64\" aria-hidden=\"true\"><path fill=\"#e39a1f\" d=\"M8 8h12v13H8zM8 25.5h12v13H8zM8 43h12v13H8z\"/><path fill=\"currentColor\" d=\"M24 8h15a16 16 0 0 1 7 30.4L58 56H43L33 40h-9V28h14a4 4 0 0 0 0-8H24z\"/></svg>";
/// The panel shows every line of a short list, else only the group of the page.
const PANEL: usize = 60;
fn panel(groups: &[Group], path: &str) -> String {
    let all = groups.iter().map(|g| g.links.len()).sum::<usize>() <= PANEL;
    let mut o = String::from("<nav class=\"sd\" id=\"sd\">");
    let mut marked = false;
    for g in groups {
        let own = g.path.as_deref() == Some(path);
        let open = all || own || g.links.iter().any(|l| l.2 == path);
        o += &match &g.path { Some(p) => format!("<h4><a href=\"~/{p}\"{}>{}</a></h4>", if own { " class=\"on\" aria-current=\"page\"" } else { "" }, esc(&g.title)), None => format!("<h4>{}</h4>", esc(&g.title)) };
        if !open { continue }
        for (pic, t, p) in &g.links { let on = p == path && !marked; marked |= on; o += &format!("<a href=\"~/{p}\"{}>{}{}</a>", if on { " class=\"on\" aria-current=\"page\"" } else { "" }, icon(pic), esc(t)) }
    }
    o + "</nav>"
}
/// The page as a file. `others`: languages that have this page.
fn whole(p: &Page, s: &Site, n: usize, langs: &[(&str, usize)], guides: bool) -> String {
    let code = LANGS.iter().find(|l| l.1 == n).unwrap().0;
    let up = "../".repeat(p.path.matches('/').count());
    let name = if p.also.is_empty() { p.title.clone() } else { format!("{} ({})", p.title, p.also) };
    let title = if p.part == Part::Home { w(n, "docs").to_string() } else { format!("{name} · {}", w(n, "docs")) };
    let about = strip(&p.lead);
    let mut h = format!("<!doctype html>\n<html lang=\"{code}\" data-theme=\"light\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{}</title>\n", esc(&title));
    if !about.is_empty() { h += &format!("<meta name=\"description\" content=\"{}\">\n", about.chars().take(200).collect::<String>().replace('"', "&quot;")) }
    for (l, _) in langs { h += &format!("<link rel=\"alternate\" hreflang=\"{l}\" href=\"~/../{l}/{}\">", p.path) }
    h += &format!("\n<link rel=\"icon\" href=\"~/../icon.svg\"><link rel=\"stylesheet\" href=\"~/../site.css\"><script src=\"~/../site.js\" data-lang=\"{code}\" data-up=\"{}\"></script></head><body>\n", if up.is_empty() { "./" } else { &up });
    let mut b = format!("<a class=\"skip\" href=\"#main\">{}</a><header>", w(n, "skip"));
    b += &format!("<button class=\"ib\" id=\"mt\" aria-label=\"{}\" aria-expanded=\"false\" aria-controls=\"sd\"{}>{}</button><a class=\"lg\" href=\"~/index.html\" aria-label=\"{}\">{LOGO}<span>{}</span></a>\n<nav class=\"tp\">", w(n, "menu"), "", icon("menu"), w(n, "docs"), w(n, "docs"));
    let tops: Vec<(&str, &str, bool)> = [("ref/index.html", "ref", p.part == Part::Ref), ("dev/index.html", "dev", p.part == Part::Developer), ("guide/index.html", "guide", p.part == Part::Guide), ("standards/index.html", "std", p.part == Part::Standards), ("solutions/index.html", "how", p.part == Part::Solutions), ("install/index.html", "adm", p.part == Part::Install)].into_iter().filter(|t| guides || t.1 != "guide").collect();
    let top = |b: &mut String| for (to, key, on) in &tops { *b += &format!("<a href=\"~/{to}\"{}>{}</a>", if *on { " class=\"on\"" } else { "" }, w(n, key)) };
    top(&mut b);
    b += &format!("</nav><span class=\"sp\"></span>\n<button class=\"fd\" data-s>{}{}<kbd>Ctrl K</kbd></button><select class=\"lng\" aria-label=\"{}\">", icon("search"), w(n, "search"), w(n, "language"));
    for (l, k) in LANGS { b += &format!("<option value=\"~/../{l}/{}\"{} lang=\"{l}\">{}</option>", if langs.iter().any(|x| x.0 == l) { p.path.as_str() } else { "index.html" }, if l == code { " selected" } else { "" }, w(k, "lang")) }
    b += &format!("</select><button class=\"ib\" id=\"th\" aria-label=\"{}\">{}{}</button></header>\n", w(n, "theme"), icon("moon"), icon("sun"));
    let groups = match p.part { Part::Home => None, Part::Ref => Some("ref"), Part::Developer => Some("dev"), Part::Install => Some("install"), Part::Standards => Some("standards"), Part::Solutions => Some("solutions"), Part::More => Some("more"), Part::Guide => Some(p.path.split('/').nth(1).unwrap_or("")) }.and_then(|k| s.nav.iter().find(|x| x.0 == k)).map(|x| &x.1);
    if p.wide {
        // on a phone the menu of a page without a panel leads to the parts
        b += "<nav class=\"sd wide\" id=\"sd\">"; top(&mut b); b += "</nav>";
        b += &format!("<main id=\"main\" class=\"w\">{}</main>", p.html);
    } else {
        b += "<div class=\"pg\">";
        b += &groups.map_or_else(|| "<nav class=\"sd\" id=\"sd\"></nav>".into(), |g| panel(g, &p.path));
        b += "<main id=\"main\">";
        if !p.crumbs.is_empty() { b += "<div class=\"cr\">"; for (k, (t, to)) in p.crumbs.iter().enumerate() { if k > 0 { b += &icon("chevron-right") } b += &to.as_ref().map_or_else(|| format!("<span>{}</span>", esc(t)), |to| a(to, t)) } b += "</div>" }
        b += &format!("<h1>{}</h1>", esc(&p.title));
        if !p.lead.is_empty() { b += &format!("<p class=\"ld\">{}</p>\n", p.lead) }
        if !p.tags.is_empty() { b += &format!("<div class=\"tg\">{}</div>\n", p.tags) }
        b += &p.html;
        b += &format!("<div class=\"fb\"><span>{}</span><button data-t=\"{}\">{}</button><a class=\"bt\" href=\"{SOURCE}/issues/new?title={}\" title=\"{}\" rel=\"noopener\">{}</a><span class=\"sp\"></span>", w(n, "fb"), w(n, "thanks"), w(n, "yes"), percent(&format!("Docs: {} ({code}/{})", p.title, p.path)), w(n, "tell"), w(n, "no"));
        if let Some(f) = &p.source { b += &format!("<a href=\"{SOURCE}/edit/main/{}\" rel=\"noopener\">{}</a>", percent(f), w(n, "mend")) }
        b += "</div>";
        // the lines of the panel one after another; an index begins them
        let row: Vec<(&str, &str)> = groups.into_iter().flatten().flat_map(|g| &g.links).map(|l| (l.1.as_str(), l.2.as_str())).collect();
        let at = row.iter().position(|x| x.1 == p.path);
        let (before, after) = match at { Some(k) => (k.checked_sub(1).map(|k| row[k]), row.get(k + 1).copied()), None => (None, None) };
        if before.is_some() || after.is_some() {
            b += "<div class=\"pn\">";
            for (x, key) in [(before, "prev"), (after, "next")] { b += &x.map_or_else(|| "<span></span>".into(), |(t, to)| format!("<a href=\"~/{to}\"><small>{}</small>{}</a>", w(n, key), esc(t))) }
            b += "</div>";
        }
        b += "</main>";
        if p.heads.len() > 1 { b += &format!("<nav class=\"toc\" aria-label=\"{0}\"><b>{0}</b>{1}</nav>", w(n, "here"), p.heads.iter().map(|(i, t)| format!("<a href=\"#{i}\">{}</a>", esc(t))).collect::<String>()) }
        b += "</div>";
    }
    b += &format!("\n<div id=\"dl\" hidden role=\"dialog\" aria-modal=\"true\" aria-label=\"{0}\"><div><div class=\"ip\">{1}<input id=\"q\" type=\"text\" role=\"combobox\" aria-expanded=\"true\" aria-controls=\"rs\" aria-label=\"{0}\" placeholder=\"{2}\" autocomplete=\"off\" spellcheck=\"false\"></div><div class=\"rs\" id=\"rs\" role=\"listbox\" aria-label=\"{0}\"></div><p class=\"mu no\" id=\"no\" role=\"status\" data-t=\"{3}\" hidden></p><div class=\"ft\">{4}</div></div></div>", w(n, "search"), icon("search"), w(n, "search_in"), w(n, "search_no"), w(n, "search_ft"));
    b += &format!("<span id=\"cp\" hidden>{}</span>", w(n, "copied"));
    // icons that are on this page, and those the search may show
    let mut names: Vec<&str> = ICONS.keys().copied().filter(|k| b.contains(&format!("#i-{k}\"")) || SEARCH_ICONS.contains(k)).collect();
    names.sort();
    h += &format!("<!-- Icons: Lucide, ISC and MIT licences, lucide.dev/license --><svg class=\"ic\" aria-hidden=\"true\">{}</svg>\n", names.iter().map(|k| format!("<symbol id=\"i-{k}\" viewBox=\"0 0 24 24\">{}</symbol>", ICONS[k])).collect::<String>());
    (h + &b + "\n</body></html>\n").replace("\"~/../", &format!("\"{up}../")).replace("\"~/", &format!("\"{}", if up.is_empty() { "./" } else { &up }))
}
/// Icons of the results are drawn by the page the search is opened on.
const SEARCH_ICONS: &[&str] = &["text", "calculator", "calendar", "table", "braces", "triangle-alert", "code", "database", "layers", "folder", "binary", "globe", "scan-barcode", "printer", "app-window", "book-open", "server", "file-text", "chart-column", "boxes", "wrench", "circle-check", "lightbulb", "bot", "warehouse", "wallet", "tag", "shopping-cart", "puzzle", "key-round"];
fn strip(h: &str) -> String { let mut o = String::new(); let mut tag = false; for c in h.chars() { match c { '<' => tag = true, '>' => tag = false, _ if !tag => o.push(c), _ => {} } } o }
fn percent(t: &str) -> String { t.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn unesc(t: &str) -> String { t.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&") }
fn js(t: &str) -> String {
    let mut o = String::from("\"");
    for c in t.chars() { match c { '"' => o += "\\\"", '\\' => o += "\\\\", '\n' | '\r' | '\u{2028}' | '\u{2029}' => o.push(' '), '<' => o += "\\u003c", c if (c as u32) < 32 => {} _ => o.push(c) } }
    o + "\""
}
/// `[icon, title, text, path, other words]` of each page and of each member of an object.
fn index(s: &Site, others: &[&HashMap<String, String>]) -> String {
    let mut o = String::from("window.registrIndex=[");
    for p in s.pages.iter().filter(|p| p.part != Part::Home) {
        let pic = if SEARCH_ICONS.contains(&p.icon.as_str()) { p.icon.as_str() } else { match p.part { Part::Install => "server", _ => "book-open" } };
        let title = if p.also.is_empty() { p.title.clone() } else { format!("{} / {}", p.title, p.also) };
        let place = if p.lead.is_empty() || p.part != Part::Ref { p.crumbs.iter().map(|c| c.0.as_str()).collect::<Vec<_>>().join(", ") } else { String::new() };
        let lead = unesc(&strip(&p.lead));
        let note = match (place.is_empty(), lead.is_empty()) { (true, _) => lead, (_, true) => place, _ => format!("{place}: {lead}") };
        let mut more = p.words.clone();
        for x in others { if let Some(t) = x.get(&p.path).filter(|t| **t != title) { more.push(' '); more += t } }
        o += &format!("[{},{},{},{},{}],\n", js(pic), js(&title), js(&note), js(&p.path), js(&more));
        for (t, d, id) in &p.inside { o += &format!("[{},{},{},{},\"\"],\n", js(pic), js(t), js(d), js(&format!("{}#{id}", p.path))) }
    }
    o + "];\n"
}
/// Writes the site into the folder `out`. A configuration is a folder of XML, a project of EDT or a `.cf` file. Files of an earlier site with other names stay: the folder is the reader's.
pub fn build(out: &Path, configurations: &[&Path]) -> Result<Built, String> {
    let mut b = Built::default();
    let mut names = HashSet::new();
    let mut read: Vec<(String, std::path::PathBuf, &Path)> = vec![];
    for c in configurations { let mut s = guide::short(c); while !names.insert(s.clone()) { s.push('_') } read.push((s, crate::source::xml(c)?, c)) }
    let mut sites = vec![];
    let mut files: Vec<(String, Vec<u8>)> = vec![("site.css".into(), CSS.into()), ("site.js".into(), JS.into()), ("icon.svg".into(), format!("<svg xmlns=\"http://www.w3.org/2000/svg\"{}", LOGO.strip_prefix("<svg").unwrap().replace("currentColor", "#0b6b5d")).into_bytes()), (".nojekyll".into(), vec![])];
    for (code, n) in LANGS {
        let mut s = Site::default();
        let known = crate::tr::within(code, || guide::write(&mut s, n, &read, &mut files))?;
        b.objects = known.iter().map(|k| k.objects).sum();
        home(&mut s, n, &known);
        reference(&mut s, n);
        developer(&mut s, n);
        book::write(&mut s, n);
        solutions::write(&mut s, n);
        install(&mut s, n);
        more(&mut s, n);
        sites.push((code, n, s, !known.is_empty()));
    }
    let titles: Vec<HashMap<String, String>> = sites.iter().map(|x| x.2.pages.iter().map(|p| (p.path.clone(), if p.also.is_empty() { p.title.clone() } else { format!("{} / {}", p.title, p.also) })).collect()).collect();
    for (k, (code, n, s, guides)) in sites.iter().enumerate() {
        for p in &s.pages {
            let langs: Vec<(&str, usize)> = sites.iter().zip(&titles).filter(|(_, t)| t.contains_key(&p.path)).map(|(x, _)| (x.0, x.1)).collect();
            files.push((format!("{code}/{}", p.path), whole(p, s, *n, &langs, *guides).into_bytes()));
            b.pages += 1;
        }
        files.push((format!("search.{code}.js"), index(s, &titles.iter().enumerate().filter(|x| x.0 != k).map(|x| x.1).collect::<Vec<_>>()).into_bytes()));
    }
    files.push(("index.html".into(), format!("<!doctype html>\n<html lang=\"en\" data-theme=\"light\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Registr</title>\n<link rel=\"icon\" href=\"icon.svg\"><link rel=\"stylesheet\" href=\"site.css\"><script src=\"site.js\" data-root=\"1\"></script></head><body><main class=\"hm\"><h1>Registr</h1><p class=\"ld\">{}</p><div class=\"qq\">{}</div></main></body></html>\n", w(2, "root_ld"), LANGS.iter().map(|(l, n)| format!("<a href=\"{l}/index.html\" hreflang=\"{l}\" lang=\"{l}\">{}</a>", w(*n, "lang"))).collect::<String>()).into_bytes()));
    b.pages += 1;
    let mut made = HashSet::new();
    for (name, body) in &files {
        let at = out.join(name);
        if let Some(d) = at.parent() { if made.insert(d.to_path_buf()) { std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))? } }
        // the time of a file that has not changed stays: a server gives it from the memory of a browser
        if std::fs::read(&at).is_ok_and(|was| was == *body) { continue }
        std::fs::write(&at, body).map_err(|e| format!("{}: {e}", at.display()))?;
    }
    b.files = files.len();
    b.bytes = files.iter().map(|f| f.1.len() as u64).sum();
    Ok(b)
}
