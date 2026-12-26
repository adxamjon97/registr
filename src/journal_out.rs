//! The event journal goes to a file, a page at a time, so that a window can show how far it is.
use crate::interp::{Exc, Interp, Res};
use crate::journal::{Entry, Filter};
use crate::journal_call::COLS;
use crate::value::{self, Value};
use std::io::Write;

const PAGE: usize = 500;
/// The kinds a person may choose: XML with the names of the journal of 1C, and a table for Excel.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Kind { Xml, Csv }
/// A file that is being written; the events that come later are not in it. It has `.part` in its name until it is whole; what was given up is taken away.
pub struct Saving { o: std::io::BufWriter<std::fs::File>, path: String, kind: Kind, f: Filter, at: Option<(i64, i64)>, whole: bool, pub count: usize }

/// What XML 1.0 cannot have is left out.
pub(crate) fn xml(s: &str) -> String { s.chars().filter(|c| !matches!(c, '\0'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}')).fold(String::new(), |mut o, c| { match c { '&' => o += "&amp;", '<' => o += "&lt;", '>' => o += "&gt;", '\r' => o += "&#13;", c => o.push(c) } o }) }
/// A cell of a table; a text that Excel would take for a formula stays a text.
fn csv(s: &str) -> String {
    let s = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{s}") } else { s.into() };
    if s.contains(['"', ';', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
}
pub(crate) const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<v8e:EventLog xmlns:v8e=\"http://v8.1c.ru/eventLog\">\n";
pub(crate) const TAIL: &str = "</v8e:EventLog>\n";

impl Interp {
    /// One event as an element: the names are those of the journal of 1C, the data are only their text.
    pub(crate) fn event_element(&self, e: &Entry) -> Res<String> {
        let mut r = String::from("\t<v8e:Event>");
        for (k, c) in COLS.iter().enumerate() {
            let v = match k {
                0 | 14 => { let v = self.event_cell(e, k); if let Value::Sys(t, n) = &v { crate::builtins::enum_english(t, n).map_or("", |x| x.1).into() } else { String::new() } }
                1 => value::date_text(e.date, "yyyy-MM-ddTHH:mm:ss"), 12 => e.data_text.clone(), 13 => continue, _ => self.text(&self.event_cell(e, k))?.replace('\u{a0}', ""),
            };
            r += &format!("<v8e:{0}>{1}</v8e:{0}>", c.1, xml(&v));
        }
        Ok(r + "</v8e:Event>\n")
    }
    fn event_line(&self, e: &Entry) -> String {
        [value::date_text(e.date, "dd.MM.yyyy HH:mm:ss"), e.level.name().into(), Interp::event_title(&e.event).into(), e.user_name.clone(), e.computer.clone(), e.session.to_string(), self.event_meta(&e.metadata), e.data_text.clone(), e.comment.clone(), e.status.name().into()].map(|s| csv(&s)).join(";") + "\r\n"
    }
    /// Begins a file with the events of a filter: a table for `.csv`, else XML.
    pub fn save_events(&self, path: &str, f: &Filter) -> Res<Saving> {
        if !self.may_see_events() { self.events(f, None, 1)?; }
        let kind = if path.to_lowercase().ends_with(".csv") { Kind::Csv } else { Kind::Xml };
        let mut s = Saving { o: std::io::BufWriter::new(std::fs::File::create(part(path)).map_err(|x| Exc::from(format!("{path}: {x}")))?), path: path.into(), kind, f: Filter { to: Some(f.to.unwrap_or(i64::MAX).min(value::now())), ..f.clone() }, at: None, whole: false, count: 0 };
        // the mark at the beginning tells Excel that this is UTF-8
        s.put(&match kind { Kind::Xml => HEAD.to_string(), Kind::Csv => format!("\u{feff}{}\r\n", ["Дата", "Уровень", "Событие", "Пользователь", "Компьютер", "Сеанс", "Метаданные", "Данные", "Комментарий", "Транзакция"].join(";")) })?;
        Ok(s)
    }
}
fn part(path: &str) -> String { format!("{path}.part") }
impl Drop for Saving { fn drop(&mut self) { if !self.whole { let _ = std::fs::remove_file(part(&self.path)); } } }
impl Saving {
    fn put(&mut self, t: &str) -> Res<()> { self.o.write_all(t.as_bytes()).map_err(|x| format!("{}: {x}", self.path).into()) }
    /// Writes one more page, the oldest events first. True: the file is whole.
    pub fn step(&mut self, i: &Interp) -> Res<bool> {
        let page = i.events_up(&self.f, self.at, PAGE)?;
        for e in &page { let t = if self.kind == Kind::Xml { i.event_element(e)? } else { i.event_line(e) }; self.put(&t)? }
        self.count += page.len();
        self.at = page.last().map(Entry::place);
        if page.len() == PAGE { return Ok(false) }
        if self.kind == Kind::Xml { self.put(TAIL)? }
        self.o.flush().and_then(|_| std::fs::rename(part(&self.path), &self.path)).map_err(|x| Exc::from(format!("{}: {x}", self.path)))?;
        self.whole = true;
        Ok(true)
    }
}
