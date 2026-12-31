//! The pages of our standards: the list and a page for each.
use super::md::{self, esc};
use super::rules::{ALL, Chapter, Rule};
use super::{Group, LANGS, Page, Part, Site, a, icon, labels, text, w};

/// The page of a standard: `standards/s-1.html`.
pub(crate) fn path(number: &str) -> String { format!("standards/{}.html", number.to_lowercase()) }

pub(crate) fn write(site: &mut Site, lang: usize) {
    site.pages.push(list(lang));
    for chapter in ALL.iter() { site.pages.extend(chapter.rules.iter().map(|rule| page(chapter, rule, lang))) }
    let group = |chapter: &Chapter| Group { title: chapter.title[lang].into(), path: None, links: chapter.rules.iter().map(|rule| (chapter.icon.into(), format!("{} {}", rule.number, rule.title[lang]), path(rule.number))).collect() };
    site.nav.push(("standards".into(), ALL.iter().map(group).collect()));
}

fn list(lang: usize) -> Page {
    let mut page = Page::new("standards/index.html", Part::Standards, "circle-check", w(lang, "std"));
    page.lead = w(lang, "std_ld").into();
    page.words = LANGS.iter().map(|(_, other)| w(*other, "std")).collect::<Vec<_>>().join(" ");
    let chips = ["all", "important", "speed", "reading", "self"].map(|key| format!("<button data-f=\"{key}\" aria-pressed=\"{}\">{}</button>", key == "all", esc(&capital(w(lang, key)))));
    page.html += &format!("<div class=\"chips\">{}</div>\n", chips.concat());
    for chapter in ALL.iter() {
        page.head(chapter.id, chapter.title[lang]);
        page.html += "<div class=\"ls\">";
        for rule in &chapter.rules {
            let itself = if rule.is_checked() { format!("{}{}", icon("check"), w(lang, "self")) } else { String::new() };
            page.html += &format!("<a href=\"~/{}\" data-w=\"{} {}\"><span class=\"num\">{}</span><span class=\"t\">{}</span><span class=\"w {1}\">{}</span><span class=\"au\">{itself}</span></a>", path(rule.number), rule.weight.key(), if rule.is_checked() { "self" } else { "" }, rule.number, esc(rule.title[lang]), w(lang, rule.weight.key()));
        }
        page.html += "</div>\n";
    }
    page.head("check", w(lang, "std_all_h"));
    page.html += &md::code("registr check savdo.cf --standards", "", None, &labels(lang));
    page.html += &format!("<p>{}</p>\n", text(&w(lang, "std_tell").replace("{n}", "S-1")));
    page
}

fn page(chapter: &Chapter, rule: &Rule, lang: usize) -> Page {
    let mut page = Page::new(path(rule.number), Part::Standards, chapter.icon, rule.title[lang]);
    page.crumbs = vec![(w(lang, "std").into(), Some("standards/index.html".into())), (chapter.title[lang].into(), Some(format!("standards/index.html#{}", chapter.id)))];
    page.lead = text(rule.lead[lang]);
    page.words = format!("{} {} {}", rule.number, rule.title.join(" "), chapter.title.join(" "));
    page.source = Some("src/docs/standards.txt".into());
    page.tag("", rule.number, false);
    page.tag("", w(lang, rule.weight.key()), false);
    if rule.is_checked() { page.tag("circle-check", w(lang, "self"), true) }

    page.head("why", w(lang, "std_why"));
    rule.why.iter().for_each(|why| page.html += &format!("<p>{}</p>\n", text(why[lang])));
    if !rule.measured.is_empty() {
        page.table(&["", w(lang, "std_was"), w(lang, "std_is")], rule.measured.iter().map(|row| vec![text(row.what[lang]), esc(row.wrong), format!("<b>{}</b>", esc(row.right))]));
        page.html += &format!("<p class=\"mu\">{}</p>\n", text(w(lang, "std_measured")));
    }
    for (id, key, pic, code) in [("wrong", "std_bad", "x", &rule.wrong), ("right", "std_good", "check", &rule.right)] {
        page.head(id, w(lang, key));
        // the mark stands before the name of the language
        page.html += &md::code(code, "bsl", None, &labels(lang)).replacen("<div class=\"cd\"><div class=\"hd\">", &format!("<div class=\"cd {id}\"><div class=\"hd\">{}", icon(pic)), 1);
    }
    if let Some(unless) = &rule.unless { page.head("unless", w(lang, "std_unless")); page.html += &format!("<p>{}</p>\n", text(unless[lang])) }
    page.head("check", w(lang, "std_check"));
    if rule.is_checked() {
        page.html += &md::code("registr check savdo.cf --standards", "", Some(&format!("CommonModules/{}/Ext/Module.bsl:48 {} {}", if lang == 2 { "Trade" } else { "Торговля" }, rule.number, rule.title[0])), &labels(lang));
        page.html += &format!("<p>{}</p>\n", text(&w(lang, "std_tell").replace("{n}", rule.number)));
    } else { page.html += &format!("<p>{}</p>\n", esc(w(lang, "std_hand"))) }
    page.head("near", w(lang, "std_near"));
    let near = rule.near.iter().filter_map(|number| super::rules::find(number)).map(|other| format!("<li>{}</li>", a(&path(other.number), &format!("{} {}", other.number, other.title[lang]))));
    page.html += &format!("<ul>{}</ul>\n", near.collect::<String>());
    page
}

fn capital(word: &str) -> String { let mut letters = word.chars(); letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect()) }
