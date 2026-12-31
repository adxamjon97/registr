//! The documentation site as a reader and a server meet it: every page is there, every link leads somewhere, nothing is asked of the network.
use registr::docs::{LANGS, build, md, slug};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

fn root() -> &'static Path { Path::new(env!("CARGO_MANIFEST_DIR")) }
fn built(name: &str) -> (PathBuf, registr::docs::Built) {
    let out = std::env::temp_dir().join(format!("registr-site-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    let b = build(&out, &[&root().join("examples/savdo")]).unwrap();
    (out, b)
}
fn files(d: &Path, v: &mut Vec<PathBuf>) { for e in std::fs::read_dir(d).unwrap().flatten() { let p = e.path(); if p.is_dir() { files(&p, v) } else { v.push(p) } } }
/// Values of an attribute.
fn values<'a>(t: &'a str, a: &str) -> Vec<&'a str> { let k = format!(" {a}=\""); t.match_indices(&k).map(|(i, _)| { let r = &t[i + k.len()..]; &r[..r.find('"').unwrap()] }).collect() }
fn plain(p: &Path) -> PathBuf { let mut o = PathBuf::new(); for c in p.components() { if c.as_os_str() == ".." { o.pop(); } else { o.push(c) } } o }

#[test]
fn no_link_is_broken_and_nothing_is_asked_of_the_network() {
    let (out, b) = built("links");
    let mut all = vec![];
    files(&out, &mut all);
    let pages: HashMap<PathBuf, String> = all.iter().filter(|p| p.extension().is_some_and(|e| e == "html")).map(|p| (p.clone(), std::fs::read_to_string(p).unwrap())).collect();
    assert_eq!(pages.len(), b.pages);
    assert_eq!(all.len(), b.files);
    let ids: HashMap<&PathBuf, HashSet<&str>> = pages.iter().map(|(p, t)| (p, values(t, "id").into_iter().collect())).collect();
    let mut bad = vec![];
    let mut links = 0;
    let mut check = |from: &Path, to: &str| {
        links += 1;
        let (f, id) = to.split_once('#').unwrap_or((to, ""));
        let at = if f.is_empty() { from.to_path_buf() } else { plain(&from.parent().unwrap().join(f)) };
        if !at.is_file() || (!id.is_empty() && !ids[&at].contains(id)) { bad.push(format!("{}: {to}", from.strip_prefix(&out).unwrap().display())) }
    };
    for (p, t) in &pages {
        let name = p.strip_prefix(&out).unwrap().display();
        assert_eq!(values(t, "id").len(), ids[p].len(), "{name}: один id дважды");
        assert_eq!(t.matches("<h1").count(), 1, "{name}: заголовков первого уровня");
        assert!(t.contains("<title>") && !t.contains("<title></title>") && t.contains("<html lang="), "{name}");
        // files of the site only; other sites are for a click of a person
        for x in values(t, "src") { assert!(!x.contains(':') && !x.starts_with("//"), "{name}: {x}"); if !x.starts_with("data") { check(p, x) } }
        for part in t.split('<') {
            for x in values(part, "href") {
                if x.starts_with("https://") { assert!(part.starts_with("a "), "{name}: {part}"); continue }
                if x.starts_with("#i-") { assert!(t.contains(&format!("id=\"{}\"", &x[1..])), "{name}: нет значка {x}"); continue }
                check(p, x);
            }
            if part.starts_with("option") { for x in values(part, "value") { check(p, x) } }
            if part.starts_with("img") { assert!(values(part, "alt").iter().any(|a| !a.is_empty()), "{name}: картинка без подписи") }
        }
        // a policy without inline scripts and styles stays possible
        assert!(!t.contains("<style") && !t.contains(" style=") && !t.contains(" onclick=") && !t.contains("<script>") && !t.contains("javascript:"), "{name}");
        for never in [concat!("eko", "tizim"), "reja-", "~/", "undefined"] { assert!(!t.contains(never) || (never == "~/" && t.contains("<code>~/")), "{name}: {never}") }
    }
    // answers of the search are pages, too
    for (l, _) in LANGS {
        let t = std::fs::read_to_string(out.join(format!("search.{l}.js"))).unwrap();
        let mut n = 0;
        for line in t.lines().filter(|x| x.trim_end_matches("];").len() > 5 && x.contains("[\"")) { let p: Vec<&str> = line.split("\",\"").collect(); assert_eq!(p.len(), 5, "{line}"); check(&out.join(l).join("index.html"), p[3]); n += 1 }
        assert!(n > 300, "{l}: в поиске {n}");
        assert!(!t.contains("reja-") && !t.contains(concat!("eko", "tizim")));
    }
    println!("страниц {}, ссылок {links}, {} КБ", b.pages, b.bytes / 1024);
    assert!(bad.is_empty(), "никуда не ведут {}:\n{}", bad.len(), bad.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
    // the same address in every language, and the same places in a page: the switch keeps both
    for (p, t) in &pages {
        let Ok(rest) = p.strip_prefix(out.join("uz")) else { continue };
        let heads = |t: &str| t.split("<h2").skip(1).map(|x| values(&x[..x.find('>').unwrap() + 1], "id").join("")).collect::<Vec<_>>();
        for l in ["ru", "en"] { let o = pages.get(&out.join(l).join(rest)).unwrap_or_else(|| panic!("{l}: нет {}", rest.display())); if rest.starts_with("ref") || rest.starts_with("guide") { assert_eq!(heads(t), heads(o), "{l}: {}", rest.display()) } }
    }
    std::fs::remove_dir_all(&out).unwrap();
}

#[test]
fn the_guide_says_what_the_configuration_does() {
    let (out, b) = built("guide");
    assert!(b.objects >= 13, "{}", b.objects);
    let t = std::fs::read_to_string(out.join("uz/guide/savdo/document-realizatsiya.html")).unwrap();
    for x in ["<h1>Tovar sotiş</h1>", "Miqdor kamayadi", "Qarz şu mijozga yoziladi. <b>Majburiy</b>", "accumulationregister-raschety.html", "sotuv.png", "Продавец", "Накладная"] { assert!(t.contains(x), "{x}") }
    let t = std::fs::read_to_string(out.join("ru/guide/savdo/accumulationregister-ostatkitovarov.html")).unwrap();
    for x in ["Поступление товара", "Реализация"] { assert!(t.contains(x), "{x}") }
    // payment: money of a customer lowers the debt, money to a supplier raises it: told by the module, without a text by hand
    let bare = std::env::temp_dir().join(format!("registr-site-bare-{}", std::process::id()));
    copy(&root().join("examples/savdo"), &bare.join("cf"));
    let two = bare.join("out");
    build(&two, &[&bare.join("cf")]).unwrap();
    let t = std::fs::read_to_string(two.join("en/guide/cf/document-oplata.html")).unwrap();
    assert!(t.contains("A receipt or an expense"), "{t}");
    let t = std::fs::read_to_string(two.join("en/guide/cf/document-realizatsiya.html")).unwrap();
    assert!(t.contains("Expense: it falls") && t.contains("A record is added") && t.contains("Receipt: it grows"));
    let _ = std::fs::remove_dir_all(&bare);
    std::fs::remove_dir_all(&out).unwrap();
}
fn copy(a: &Path, b: &Path) { std::fs::create_dir_all(b).unwrap(); for e in std::fs::read_dir(a).unwrap().flatten() { let to = b.join(e.file_name()); if e.path().is_dir() { copy(&e.path(), &to) } else { std::fs::copy(e.path(), to).unwrap(); } } }

/// The new alphabet: Ş Ç Ö Ğ, never two letters or an apostrophe for one sound.
#[test]
fn uzbek_texts_use_the_new_alphabet() {
    let mut texts: Vec<(String, String)> = vec![];
    for l in include_str!("../src/docs/words.txt").lines().filter(|l| !l.starts_with('#')) { if let Some(t) = l.split('|').nth(2) { texts.push((l.split('|').next().unwrap().into(), t.into())) } }
    let list = std::fs::read_to_string(root().join("src/docs/ref.txt")).unwrap();
    for l in list.lines().filter(|l| !l.starts_with('#')) { let c: Vec<&str> = l.split('|').collect(); if c.len() >= 3 { texts.push((c[0].into(), c[c.len() - 2].into())) } }
    let mut v = vec![];
    files(&root().join("docs/site"), &mut v);
    for p in v.iter().filter(|p| p.to_string_lossy().ends_with(".uz.md")) { texts.push((p.display().to_string(), std::fs::read_to_string(p).unwrap())) }
    assert!(texts.len() > 900, "{}", texts.len());
    for (from, t) in &texts {
        // code and addresses are not words
        let mut words = String::new();
        let mut code = false;
        for l in t.lines() { if l.starts_with("icon: ") { continue } if l.starts_with("```") { code = !code } else if !code { for (k, p) in l.split('`').enumerate() { if k % 2 == 0 { words += p; words.push(' ') } } } }
        for w in words.split(|c: char| c.is_whitespace() || "()[],.;:«»".contains(c)) {
            let low = w.to_lowercase();
            if w.is_ascii() && w.chars().any(|c| c.is_ascii_digit()) { continue }
            if low.contains('/') || ["shift", "dashboard", "push", "refresh", "hash", "sha", "patch", "circle-check", "apache", "bash", "powershell", "timeshift", "flash", "github", "sharp", "attach", "fetch", "tech"].iter().any(|x| low.contains(x)) { continue }
            assert!(!["sh", "ch", "o'", "g'", "oʻ", "gʻ", "o‘", "g‘", "o’", "g’"].iter().any(|x| low.contains(x)), "{from}: {w}");
        }
    }
}

#[test]
fn markdown_is_read_and_escaped() {
    let w = md::Labels { copy: "Copy", result: "Answer" };
    let links = |t: &str| (!t.contains(':') || t.starts_with("https://")).then(|| t.to_string());
    let read = |t: &str| md::read(t, 1, &links, &w);
    let p = read("order: 3\ntags: user Me\n\n# A <b>title</b>\n\nThe `lead` of it.\n\n## One & two\n\n<script>alert(1)</script> and [a link](x\"y.html), [no](javascript:alert(1)) **bold `a*b`**\n\n1. first\n   more\n   - inner `|`\n2. second\n\n| a | b |\n|---|---|\n| `x|y` | <i> |\n\n> !careful\n\n![pic](../secret.png)\n![pic](a.png)\n\n```bsl\nЕсли А.Если < \"<b>\" Тогда // <c>\n```\n");
    assert_eq!((p.key("order"), p.title.as_str(), p.lead.as_str()), (Some("3"), "A <b>title</b>", "The `lead` of it."));
    assert_eq!(p.heads, [("s1".to_string(), "One & two".to_string())]);
    assert_eq!(p.pictures, ["a.png"]);
    for x in ["&lt;script&gt;alert(1)&lt;/script&gt;", "<a href=\"x&quot;y.html\">a link</a>", ", no) <b>bold <code>a*b</code></b>", "<li>first more<ul><li>inner <code>|</code></li></ul>\n</li><li>second</li>", "<td><code>x|y</code></td><td>&lt;i&gt;</td>", "<div class=\"nt\">", "<span class=\"k\">Если</span> А.Если &lt; <span class=\"s\">&quot;&lt;b&gt;&quot;</span>", "<span class=\"c\">// &lt;c&gt;</span>"] { assert!(p.html.contains(x), "{x}\n{}", p.html) }
    for x in ["<script", "javascript", "secret", "<i>"] { assert!(!p.html.contains(x), "{x}\n{}", p.html) }
    // text that ends in the middle of a mark is only text
    for t in ["`", "**", "[a](", "[a]", "```", "|", "> ", "- ", "1. ", "#", "a: b", "\\", "![x](", "**`**", "| a |\n|-|"] { read(t); }
    assert_eq!(slug("Реализация товаров № 5"), "Realizatsiya-tovarov-5");
    assert_eq!(slug("Çoşqun öğil"), "Choshqun-ogil");
}
