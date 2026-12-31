//! Ready solutions, read from `solutions.txt`, and their pages.
use super::refs::Three;
use super::{Group, LANGS, PLACES, Page, Part, Site, a, book, icon, labels, md, rules, text, w};
use std::sync::LazyLock;

/// A task of a shop with code that works.
#[derive(Clone, Debug)]
pub struct Solution { pub id: &'static str, pub title: Three, pub task: Three, pub steps: Vec<Three>, /** What the code shows. */ pub note: Three, pub code: String, /** What it says when it is run. */ pub says: Vec<&'static str>, pub cautions: Vec<Three>, pub near: Vec<&'static str> }

#[derive(Clone, Debug)]
pub struct Shelf { pub id: &'static str, pub icon: &'static str, pub title: Three, pub solutions: Vec<Solution> }

/// Read once; the file is a part of the program and a test keeps it right.
pub static ALL: LazyLock<Vec<Shelf>> = LazyLock::new(|| read(include_str!("solutions.txt")).expect("solutions.txt"));

/// # Errors
/// Says the line that cannot be read.
pub fn read(text: &'static str) -> Result<Vec<Shelf>, String> {
    let mut all: Vec<Shelf> = vec![];
    let mut lines = text.lines().enumerate();
    while let Some((index, line)) = lines.next() {
        if line.is_empty() || line.starts_with('#') { continue }
        let bad = |what: &str| format!("solutions.txt:{}: {what}: {line}", index + 1);
        let (mark, rest) = if line.starts_with(['*', '@', '>']) { line.split_at(1) } else { line.split_once(' ').unwrap_or((line, "")) };
        let parts: Vec<&'static str> = rest.split('|').collect();
        let three = |from: usize| -> Result<Three, String> { parts.get(from..).and_then(|three| Three::try_from(three).ok()).filter(|three| three.iter().all(|text| !text.trim().is_empty())).ok_or_else(|| bad("нужны три языка")) };
        if mark == "*" { all.push(Shelf { id: parts[0], icon: parts.get(1).ok_or_else(|| bad("нет значка"))?, title: three(2)?, solutions: vec![] }); continue }
        let shelf = all.last_mut().ok_or_else(|| bad("нет раздела"))?;
        if mark == "@" { shelf.solutions.push(Solution { id: parts[0], title: three(1)?, task: [""; 3], steps: vec![], note: [""; 3], code: String::new(), says: vec![], cautions: vec![], near: vec![] }); continue }
        let solution = shelf.solutions.last_mut().ok_or_else(|| bad("нет решения"))?;
        match mark {
            "t" => solution.task = three(0)?,
            "h" => solution.steps.push(three(0)?),
            "c" => solution.cautions.push(three(0)?),
            "s" => solution.near = rest.split(',').map(str::trim).collect(),
            ">" => solution.says.push(rest),
            "e" => { solution.note = three(0)?; solution.code = lines.by_ref().map(|(_, line)| line).take_while(|line| *line != ".").collect::<Vec<_>>().join("\n") }
            _ => return Err(bad("непонятная строка")),
        }
    }
    Ok(all)
}

fn path(id: &str) -> String { format!("solutions/{id}.html") }

pub(crate) fn write(site: &mut Site, lang: usize) {
    let mut index = Page::new("solutions/index.html", Part::Solutions, "lightbulb", w(lang, "how"));
    index.lead = w(lang, "how_ld").into();
    index.words = LANGS.iter().map(|(_, other)| w(*other, "how")).collect::<Vec<_>>().join(" ");
    for shelf in ALL.iter() {
        index.head(shelf.id, shelf.title[lang]);
        let rows = shelf.solutions.iter().map(|solution| vec![a(&path(solution.id), solution.title[lang]), text(solution.task[lang])]);
        index.table(&[w(lang, "name"), w(lang, "how_task")], rows);
        site.pages.extend(shelf.solutions.iter().map(|solution| page(shelf, solution, lang)));
    }
    site.pages.push(index);
    let group = |shelf: &Shelf| Group { title: shelf.title[lang].into(), path: None, links: shelf.solutions.iter().map(|solution| (shelf.icon.into(), solution.title[lang].into(), path(solution.id))).collect() };
    site.nav.push(("solutions".into(), ALL.iter().map(group).collect()));
}

fn page(shelf: &Shelf, solution: &Solution, lang: usize) -> Page {
    let mut page = Page::new(path(solution.id), Part::Solutions, shelf.icon, solution.title[lang]);
    page.crumbs = vec![(w(lang, "how").into(), Some("solutions/index.html".into())), (shelf.title[lang].into(), Some(format!("solutions/index.html#{}", shelf.id)))];
    page.lead = text(solution.task[lang]);
    page.words = format!("{} {} {}", solution.title.join(" "), solution.task.join(" "), shelf.title.join(" "));
    page.source = Some("src/docs/solutions.txt".into());
    page.tag("circle-check", w(lang, "how_run"), true);

    page.head("steps", w(lang, "how_steps"));
    page.html += &format!("<ol class=\"st\">{}</ol>\n", solution.steps.iter().map(|step| format!("<li>{}</li>", text(step[lang]))).collect::<String>());
    page.head("code", w(lang, "how_code"));
    page.html += &md::code(&format!("// {}\n{}", solution.note[lang], solution.code), "bsl", Some(&solution.says.join("\n")), &labels(lang));
    page.html += &format!("<p class=\"mu\">{}</p>\n", text(w(lang, "example_base")));
    solution.cautions.iter().for_each(|caution| page.html += &format!("<div class=\"nt\">{}<div>{}</div></div>\n", icon("triangle-alert"), text(caution[lang])));
    page.head("near", w(lang, "near"));
    let near = solution.near.iter().map(|name| match rules::find(name) {
        Some(rule) => a(&book::path(rule.number), &format!("{} {}", rule.number, rule.title[lang])),
        None => PLACES.get(name).map_or_else(|| (*name).to_string(), |place| a(place, name)),
    });
    page.html += &format!("<ul>{}</ul>\n", near.map(|link| format!("<li>{link}</li>")).collect::<String>());
    page
}
