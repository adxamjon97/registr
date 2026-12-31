//! The report of a comparison: one file of HTML that opens in any browser and asks nothing of the network.
use crate::compare::{Comparison, Mark, What};
use crate::join::method_at;
use crate::lines::changes;
use std::fmt::Write;

const STYLE: &str = "body{font:14px/1.5 system-ui,sans-serif;margin:24px auto;max-width:1200px;padding:0 16px;color:#222}h1{font-size:20px;margin:0}.mu{color:#666}details{border-top:1px solid #ddd;padding:6px 0 6px 20px}summary{cursor:pointer;margin-left:-20px}summary b{display:inline-block;width:16px;text-align:center}.add{color:#0b6b5a}.del{color:#b3261e}.chg{color:#7a5b00}table{border-collapse:collapse;width:100%;table-layout:fixed;font:12px/1.5 ui-monospace,monospace;margin:6px 0}td{white-space:pre-wrap;overflow-wrap:anywhere;vertical-align:top;padding:0 6px;width:50%}td.d{background:#f6dedd}td.a{background:#d9e8e4}td.h{color:#666;font-family:inherit}@media(prefers-color-scheme:dark){body{background:#1e1f20;color:#ddd}.mu,td.h{color:#999}details{border-color:#3a3b3c}td.d{background:#432e2c}td.a{background:#283a35}.add{color:#5cc3a8}.del{color:#f08a80}.chg{color:#e0b84c}}";
/// So many lines of a text that only one side has are shown.
const MOST: usize = 200;

fn esc(t: &str) -> String { crate::change::esc(t).replace('"', "&quot;") }
/// Places that differ, with the method they are in.
fn table(own: &str, other: &str) -> String {
    let (a, b): (Vec<&str>, Vec<&str>) = (own.split('\n').collect(), other.split('\n').collect());
    let mut o = String::from("<table>");
    let side = |v: &[&str], class: &str| if v.is_empty() { "<td></td>".into() } else { format!("<td class={class}>{}{}</td>", esc(&v[..v.len().min(MOST)].join("\n")), if v.len() > MOST { format!("\n{}", t!("… ещё {n} {n|строка|строки|строк}", n = v.len() - MOST)) } else { String::new() }) };
    for p in changes(&a, &b) {
        let place = method_at(&b, p.new.start);
        let _ = write!(o, "<tr><td class=h>{} {}</td><td class=h>{}</td></tr><tr>{}{}</tr>", p.old.start + 1, esc(&place), p.new.start + 1, side(&a[p.old], "d"), side(&b[p.new], "a"));
    }
    o + "</table>"
}

impl Comparison {
    /// The whole comparison as one page.
    pub fn html(&self) -> Result<String, String> {
        let c = self.counts;
        let mut o = format!("<!doctype html><html><head><meta charset=utf-8><meta name=viewport content=\"width=device-width\"><title>{0}</title><style>{STYLE}</style></head><body><h1>{0}</h1><p class=mu>{1} → {2}</p><p>{3}</p>", t!("Сравнение конфигураций"), esc(&self.names[0]), esc(&self.names[1]), self.summary());
        if c.changed + c.added + c.removed == 0 { let _ = write!(o, "<p>{}</p>", t!("Различий нет")); }
        let mut open: Vec<usize> = vec![];
        for (n, x) in self.nodes.iter().enumerate() {
            while open.last().is_some_and(|d| *d >= x.depth) { open.pop(); o.push_str("</details>") }
            let (class, sign) = match x.mark { Mark::Added => ("add", "+"), Mark::Removed => ("del", "−"), Mark::Changed => ("chg", "~") };
            let _ = write!(o, "<details><summary><b class={class}>{sign}</b> {}</summary>", esc(&x.title));
            open.push(x.depth);
            if x.group { continue }
            let [own, other] = self.texts(n)?;
            o += &match (x.what, x.mark) {
                (What::Object | What::Form | What::Template, _) => format!("<p class=mu>{}</p>", t!("Файлов: {n}", n = x.files.len())),
                _ => table(&own, &other),
            };
        }
        open.iter().for_each(|_| o.push_str("</details>"));
        Ok(o + "</body></html>\n")
    }
    /// `Изменено 5, добавлено 2, удалено 1, одинаковых 33`
    pub fn summary(&self) -> String { let c = self.counts; t!("Изменено {changed}, добавлено {added}, удалено {removed}, одинаковых {same}", changed = c.changed, added = c.added, removed = c.removed, same = c.same) }
}
