//! A spreadsheet template as it is drawn in the configurator: `Template.xml`, changed as a text.
//! What is not touched stays to the last byte, as in `form_draft.rs`. Rows and columns are counted from 0.
use crate::change::{self, esc, good_name};
use crate::form_draft::{Piece, away, child_at, ends, pretty};
use crate::meta::{N, child, parse, txt};
use crate::sheet::{Align, Area, Fill, Font};
use std::ops::Range;
use std::path::Path;

type R<T> = Result<T, String>;
type Edit = (Range<usize>, String);
/// Parts of the document in the order of the platform.
const DOCUMENT: &str = "languageSettings columns rowsItem drawing leftHeader centerHeader rightHeader leftFooter centerFooter rightFooter templateMode defaultFormatIndex height vgRows merge verticalUnmerge horizontalUnmerge namedItem printArea printSettings line font format picture";
const FORMAT: &str = "print drawingBorder font pattern border leftBorder topBorder rightBorder bottomBorder height borderColor width horizontalAlignment verticalAlignment textColor backColor textPlacement fillType containsValue hyperLink markNegatives protection textOrientation detailsUse editFormat picIndex valueType bySelectedColumns format pictureSizeMode columnSizeChange controlType indent picHorizontalAlignment autoIndent picVerticalAlignment mask";
const PRINTING: &str = "pageOrientation scale collate copies perPage topMargin leftMargin bottomMargin rightMargin headerSize footerSize fitToPage blackAndWhite printerName paper";
const CELL: &str = "f parameter pictureParameter tl detailParameter note d";
const ROW: &str = "columnsID formatIndex c empty";
const EMPTY: &str = "<document xmlns=\"http://v8.1c.ru/8.2/data/spreadsheet\" xmlns:style=\"http://v8.1c.ru/8.1/data/ui/style\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:v8ui=\"http://v8.1c.ru/8.1/data/ui\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">";

/// A side of a cell, in the order of `Style::border`.
const SIDES: [&str; 4] = ["leftBorder", "topBorder", "rightBorder", "bottomBorder"];
/// What changes in the look of a cell.
#[derive(Clone, PartialEq, Debug)]
pub enum Change {
    Font(Font),
    Across(Align),
    Down(Align),
    /// Lines at the left, top, right and bottom; `None`: the side stays as it is.
    Lines([Option<bool>; 4]),
    Wrap(bool),
    Back(Option<[u8; 3]>),
    Fore(Option<[u8; 3]>),
    /// `ЧДЦ=2`
    Format(String),
}
/// Rows or columns.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Axis { Rows, Columns }
impl Axis {
    fn ends(self) -> (&'static str, &'static str) { match self { Self::Rows => ("beginRow", "endRow"), Self::Columns => ("beginColumn", "endColumn") } }
}

/// `Template.xml`, read to be changed.
#[derive(Clone)]
pub struct Draft { file: change::Draft, /** The language of the texts. */ pub lang: String, undo: Vec<String>, redo: Vec<String> }

fn number(node: N, tag: &str) -> Option<i64> { txt(node, tag).parse().ok() }
fn all<'a, 'b>(root: N<'a, 'b>, tag: &'static str) -> impl DoubleEndedIterator<Item = N<'a, 'b>> { root.children().filter(move |node| node.tag_name().name() == tag) }
/// A tag with a plain text: put, replaced or, without a text, taken away.
fn set(body: &str, up: N, tag: &str, order: &str, text: Option<&str>, edits: &mut Vec<Edit>) {
    let xml = text.map(|text| format!("<{tag}>{text}</{tag}>"));
    match (child(up, tag), xml) {
        (Some(node), Some(xml)) => edits.push((node.range(), xml)),
        (Some(node), None) => edits.push(away(body, node)),
        (None, Some(xml)) => edits.push(child_at(body, up, tag, order, vec![xml])),
        (None, None) => {}
    }
}
/// Rows that an item of the file stands for: its first and its last.
fn stretch(item: N) -> (usize, usize) {
    let from = number(item, "index").unwrap_or(0).max(0) as usize;
    (from, number(item, "indexTo").map_or(from, |to| to.max(0) as usize).max(from))
}
/// Cells of a row with their columns: a cell without a number stands after the one before it.
fn cells<'a, 'b>(row: N<'a, 'b>) -> Vec<(usize, N<'a, 'b>)> {
    let mut next = 0;
    all(row, "c").map(|cell| {
        let column = number(cell, "i").map_or(next, |own| own.max(0) as usize);
        next = column + 1;
        (column, cell)
    }).collect()
}
fn color(value: Option<[u8; 3]>) -> Option<String> { value.map(|[red, green, blue]| format!("#{red:02X}{green:02X}{blue:02X}")) }
/// Whether `[Name]` stands in a text.
fn has_names(text: &str) -> bool { text.split('[').skip(1).any(|part| part.split(']').next().is_some_and(|name| part.contains(']') && good_name(name).is_ok())) }

impl Draft {
    const STEPS: usize = 200;
    pub fn open(path: &Path, lang: &str) -> R<Self> {
        let draft = Self { file: change::Draft::open(path)?, lang: lang.into(), undo: vec![], redo: vec![] };
        let is_sheet = draft.look(|root, _| root.tag_name().name() == "document" && root.tag_name().namespace() == Some("http://v8.1c.ru/8.2/data/spreadsheet"))?;
        is_sheet.then_some(draft).ok_or_else(|| t!("{path}: это не табличный документ", path = path.display()).to_string())
    }
    pub fn path(&self) -> &Path { &self.file.path }
    pub fn text(&self) -> &str { self.file.text() }
    pub fn changed(&self) -> bool { self.file.changed() }
    pub fn save(&mut self) -> R<()> { self.file.save() }
    pub fn can_back(&self, forward: bool) -> bool { if forward { !self.redo.is_empty() } else { !self.undo.is_empty() } }
    /// One step back, or forward again. `false`: there is none.
    pub fn back(&mut self, forward: bool) -> bool {
        let Some(text) = (if forward { self.redo.pop() } else { self.undo.pop() }) else { return false };
        let now = self.text().to_string();
        if forward { self.undo.push(now) } else { self.redo.push(now) }
        self.file.put_back(text);
        true
    }
    /// What can be undone goes with the page when it is read anew.
    pub fn keep_steps(&mut self, old: &Self) { if old.text() == self.text() { (self.undo, self.redo) = (old.undo.clone(), old.redo.clone()) } }
    /// Several changes as one step; a refused one leaves the text as it was.
    fn step<T>(&mut self, act: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        let was = self.text().to_string();
        let done = act(self);
        if done.is_err() { self.file.put_back(was) } else if was != self.text() {
            self.undo.push(was);
            self.redo.clear();
            if self.undo.len() > Self::STEPS { self.undo.remove(0); }
        }
        done
    }
    fn body(&self) -> &str { self.text().trim_start_matches('\u{feff}') }
    fn look<T>(&self, act: impl FnOnce(N, &str) -> T) -> R<T> {
        let tree = parse(self.path(), self.body())?;
        Ok(act(tree.root_element(), self.body()))
    }
    /// Places of the text that change at once; none of them lies in another.
    fn change(&mut self, act: impl FnOnce(N, &str, &mut Vec<Edit>) -> R<()>) -> R<()> {
        let mut edits = vec![];
        self.look(|root, body| act(root, body, &mut edits))??;
        if edits.is_empty() { return Ok(()) }
        edits.sort_by_key(|edit| (edit.0.start, edit.0.end));
        let mark = self.text().len() - self.body().len();
        let (body, mut text, mut from) = (self.body(), self.text()[..mark].to_string(), 0);
        for (place, new) in &edits {
            text.push_str(&body[from..place.start]);
            text.push_str(new);
            from = place.end;
        }
        text.push_str(&body[from..]);
        parse(self.path(), text.trim_start_matches('\u{feff}'))?;
        self.file.put_back(text);
        Ok(())
    }
    /// Lines of XML as the rest of the file is written: one under another or in one line.
    fn piece(&self, xml: &str) -> Piece { if self.body().contains("\n\t") { pretty(xml, ends(self.body())) } else { vec![xml.into()] } }
    fn said(&self, text: &str) -> String { format!("<v8:item><v8:lang>{}</v8:lang><v8:content>{}</v8:content></v8:item>", self.lang, esc(text)) }

    // ---- rows and cells are given a place of their own ----

    /// The row stands in the file by itself, not as one of several alike.
    fn own_row(&mut self, row: usize) -> R<()> {
        let blank = self.piece(&format!("<rowsItem><index>{row}</index><row><empty>true</empty></row></rowsItem>"));
        self.change(|root, body, edits| {
            let mut before = None;
            for item in all(root, "rowsItem") {
                let (from, till) = stretch(item);
                if from > row { break }
                before = Some(item);
                if till < row { continue }
                if from == till { return Ok(()) }
                let inner = child(item, "row").map(|own| own.range()).ok_or("rowsItem")?;
                let (whole, tabs) = (item.range(), crate::form_draft::indent(body, item.range().start));
                let head = &body[whole.start..child(item, "index").map_or(inner.start, |index| index.range().start)];
                let part = |from: usize, till: usize| {
                    let to = if till > from { format!("<indexTo>{till}</indexTo>") } else { String::new() };
                    format!("{head}<index>{from}</index>{to}{}", &body[inner.start..whole.end])
                };
                let parts = [(from, row.wrapping_sub(1), from < row), (row, row, true), (row + 1, till, row < till)];
                let text: Vec<String> = parts.into_iter().filter(|part| part.2).map(|(from, till, _)| part(from, till)).collect();
                edits.push((whole, text.join(&format!("{}{tabs}", ends(body)))));
                return Ok(())
            }
            match before {
                Some(item) => {
                    let tabs = crate::form_draft::indent(body, item.range().start);
                    edits.push((item.range().end..item.range().end, format!("{}{tabs}{}", ends(body), blank.join(tabs))));
                }
                None => match all(root, "rowsItem").next() {
                    Some(first) => {
                        let (at, tabs) = (first.range().start, crate::form_draft::indent(body, first.range().start));
                        edits.push((at..at, format!("{}{}{tabs}", blank.join(tabs), ends(body))));
                    }
                    None => edits.push(child_at(body, root, "rowsItem", DOCUMENT, blank)),
                },
            }
            if number(root, "height").unwrap_or(0) <= row as i64 { set(body, root, "height", DOCUMENT, Some(&(row + 1).to_string()), edits) }
            Ok(())
        })
    }
    /// The cell stands in the file, be it empty.
    fn own_cell(&mut self, row: usize, column: usize) -> R<()> {
        self.own_row(row)?;
        let fresh = self.piece(&format!("<c><i>{column}</i><c/></c>"));
        self.change(|root, body, edits| {
            let own = row_of(root, row)?;
            let there = cells(own);
            if there.iter().any(|cell| cell.0 == column) { return Ok(()) }
            let next = there.iter().position(|cell| cell.0 > column);
            // the one after it has counted on the one before
            if let Some((number, cell)) = next.map(|at| there[at]).filter(|(_, cell)| child(*cell, "i").is_none()) {
                let at = cell.first_element_child().map_or(cell.range().start, |first| first.range().start);
                edits.push((at..at, format!("<i>{number}</i>")));
            }
            match next.map_or(there.last(), |at| at.checked_sub(1).map(|at| &there[at])) {
                Some((_, before)) => {
                    let tabs = crate::form_draft::indent(body, before.range().start);
                    let line = if own.children().any(|node| node.is_text()) { format!("{}{tabs}", ends(body)) } else { String::new() };
                    edits.push((before.range().end..before.range().end, format!("{line}{}", fresh.join(tabs))));
                }
                None => match next.map(|at| there[at].1) {
                    Some(first) => { let (at, tabs) = (first.range().start, crate::form_draft::indent(body, first.range().start)); edits.push((at..at, format!("{}{}", fresh.join(tabs), if tabs.is_empty() { String::new() } else { format!("{}{tabs}", ends(body)) }))) }
                    None => match child(own, "empty") { Some(empty) => edits.push((empty.range(), fresh.join(crate::form_draft::indent(body, empty.range().start)))), None => edits.push(child_at(body, own, "c", ROW, fresh)) },
                },
            }
            Ok(())
        })?;
        // the document gets the column as well
        self.change(|root, body, edits| {
            let Some(main) = main_columns(root) else { return Ok(()) };
            if number(main, "size").unwrap_or(0) <= column as i64 && child(row_of(root, row)?, "columnsID").is_none() { set(body, main, "size", "id size columnsItem", Some(&(column + 1).to_string()), edits) }
            Ok(())
        })
    }

    // ---- what a cell says ----

    /// A plain text; with `[Name]` in it, it is a text with parameters.
    pub fn say(&mut self, row: usize, column: usize, text: &str) -> R<()> {
        let said = self.said(text);
        self.step(|draft| {
            draft.own_cell(row, column)?;
            let lang = draft.lang.clone();
            draft.change(|root, body, edits| {
                let cell = cell_of(root, row, column)?;
                let tail = child(cell, "parameter");
                if let Some(old) = tail { edits.push(away(body, old)) }
                match child(cell, "tl") {
                    Some(old) if text.is_empty() => edits.push(away(body, old)),
                    Some(old) => match all(old, "item").find(|item| txt(*item, "lang") == lang).and_then(|item| child(item, "content")) {
                        Some(content) => edits.push((content.range(), format!("<v8:content>{}</v8:content>", esc(text)))),
                        None => edits.push(child_at(body, old, "item", "item", vec![said])),
                    },
                    None if text.is_empty() => {}
                    None => edits.push(match tail { Some(old) => (old.range(), format!("<tl>{said}</tl>")), None => child_at(body, cell, "tl", CELL, vec![format!("<tl>{said}</tl>")]) }),
                }
                // the text has taken the place of the parameter
                if edits.len() == 2 && edits[0].0.end == edits[1].0.end && tail.is_some() { edits.remove(0); }
                Ok(())
            })?;
            draft.restyle(row, column, |format, body, edits| set(body, format, "fillType", FORMAT, has_names(text).then_some("Template"), edits))
        })
    }
    /// A parameter that a module fills: `Область.Параметры.Товар`.
    pub fn ask(&mut self, row: usize, column: usize, name: &str) -> R<()> {
        good_name(name)?;
        self.step(|draft| {
            draft.own_cell(row, column)?;
            draft.change(|root, body, edits| {
                let cell = cell_of(root, row, column)?;
                match (child(cell, "parameter"), child(cell, "tl")) {
                    (None, Some(text)) => edits.push((text.range(), format!("<parameter>{name}</parameter>"))),
                    (_, text) => {
                        set(body, cell, "parameter", CELL, Some(name), edits);
                        if let Some(text) = text { edits.push(away(body, text)) }
                    }
                }
                Ok(())
            })?;
            draft.restyle(row, column, |format, body, edits| set(body, format, "fillType", FORMAT, Some("Parameter"), edits))
        })
    }
    /// What opens by a double click on the cell: `ПараметрРасшифровки`.
    pub fn set_detail(&mut self, row: usize, column: usize, name: &str) -> R<()> {
        if !name.is_empty() { good_name(name)? }
        self.step(|draft| {
            draft.own_cell(row, column)?;
            draft.change(|root, body, edits| { set(body, cell_of(root, row, column)?, "detailParameter", CELL, Some(name).filter(|name| !name.is_empty()), edits); Ok(()) })
        })
    }
    /// Cells with nothing in them; their look stays.
    pub fn clear(&mut self, area: [usize; 4]) -> R<()> {
        self.step(|draft| {
            for row in area[0]..=area[2] {
                let filled = draft.look(|root, _| row_of(root, row).map(|own| cells(own).into_iter().filter(|(column, cell)| (area[1]..=area[3]).contains(column) && child(*cell, "c").is_some_and(|cell| cell.children().any(|part| matches!(part.tag_name().name(), "tl" | "parameter" | "detailParameter" | "pictureParameter")))).map(|cell| cell.0).collect::<Vec<_>>()).unwrap_or_default())?;
                for column in filled {
                    draft.own_cell(row, column)?;
                    draft.change(|root, _, edits| {
                        let cell = cell_of(root, row, column)?;
                        edits.push((cell.range(), child(cell, "f").map_or("<c/>".into(), |format| format!("<c><f>{}</f></c>", format.text().unwrap_or("0")))));
                        Ok(())
                    })?;
                }
            }
            Ok(())
        })
    }

    // ---- the look ----

    /// The format of the cell gets another content; an equal one is taken from the file, a new one goes to its end.
    fn restyle(&mut self, row: usize, column: usize, act: impl FnOnce(N, &str, &mut Vec<Edit>)) -> R<()> {
        let format = self.look(|root, _| cell_of(root, row, column).map(|cell| number(cell, "f").unwrap_or(0)))??;
        let new = self.format_like(format, act)?;
        self.change(|root, body, edits| { if new != format { set(body, cell_of(root, row, column)?, "f", CELL, Some(&new.to_string()), edits) } Ok(()) })
    }
    /// The number of a format that differs from another one by a change.
    fn format_like(&mut self, format: i64, act: impl FnOnce(N, &str, &mut Vec<Edit>)) -> R<i64> {
        fn squeezed(xml: &str) -> String { xml.split('<').map(str::trim_end).collect::<Vec<_>>().join("<") }
        let (text, equal, count) = self.look(|root, body| {
            let own = (format > 0).then(|| all(root, "format").nth(format as usize - 1)).flatten().map_or("<format/>", |node| &body[node.range()]);
            let head = body[root.range().start..].split_inclusive('>').next().unwrap_or("");
            let wrapped = format!("{head}{own}</document>");
            let tree = roxmltree::Document::parse(&wrapped).map_err(|fault| fault.to_string())?;
            let (node, mut edits) = (child(tree.root_element(), "format").ok_or("format")?, vec![]);
            act(node, &wrapped, &mut edits);
            edits.sort_by_key(|edit: &Edit| (edit.0.start, edit.0.end));
            let (mut text, mut from) = (String::new(), node.range().start);
            for (place, new) in edits {
                text.push_str(&wrapped[from..place.start.max(from)]);
                text.push_str(&new);
                from = place.end.max(from);
            }
            text.push_str(&wrapped[from..node.range().end.max(from)]);
            let text = squeezed(&text);
            let there: Vec<String> = all(root, "format").map(|node| squeezed(&body[node.range()])).collect();
            Ok::<_, String>((text.clone(), there.iter().position(|other| *other == text), there.len()))
        })??;
        if matches!(text.as_str(), "<format/>" | "<format></format>") && format == 0 { return Ok(0) }
        if let Some(at) = equal { return Ok(at as i64 + 1) }
        let piece = self.piece(&text);
        self.change(|root, body, edits| { edits.push(child_at(body, root, "format", DOCUMENT, piece)); Ok(()) })?;
        Ok(count as i64 + 1)
    }
    /// The number of a line of the usual width, from 0.
    fn line(&mut self) -> R<usize> {
        let (there, count) = self.look(|root, _| (all(root, "line").position(|line| line.attribute("width") == Some("1") && txt(line, "style") == "Solid"), all(root, "line").count()))?;
        if let Some(at) = there { return Ok(at) }
        let piece = self.piece("<line width=\"1\" gap=\"false\"><v8ui:style xsi:type=\"v8ui:SpreadsheetDocumentCellLineType\">Solid</v8ui:style></line>");
        self.change(|root, body, edits| { edits.push(child_at(body, root, "line", DOCUMENT, piece)); Ok(()) })?;
        Ok(count)
    }
    /// The number of a font, from 0.
    fn font(&mut self, font: &Font) -> R<usize> {
        let xml = format!("<font faceName=\"{}\" height=\"{}\" bold=\"{}\" italic=\"{}\" underline=\"{}\" strikeout=\"{}\" kind=\"Absolute\" scale=\"100\"/>", esc(&font.name), font.size, font.bold, font.italic, font.under, font.strike);
        let (there, count) = self.look(|root, body| (all(root, "font").position(|node| body[node.range()] == xml), all(root, "font").count()))?;
        if let Some(at) = there { return Ok(at) }
        self.change(|root, body, edits| { edits.push(child_at(body, root, "font", DOCUMENT, vec![xml])); Ok(()) })?;
        Ok(count)
    }
    /// The look of an area `[top, left, bottom, right]`; what changes is said for every cell.
    pub fn paint(&mut self, area: [usize; 4], change: impl Fn(usize, usize) -> Change) -> R<()> {
        self.step(|draft| {
            for (row, column) in (area[0]..=area[2]).flat_map(|row| (area[1]..=area[3]).map(move |column| (row, column))) { draft.paint_one(row, column, change(row, column))? }
            Ok(())
        })
    }
    fn paint_one(&mut self, row: usize, column: usize, change: Change) -> R<()> {
        self.own_cell(row, column)?;
        let align = |align: Align| match align { Align::Left => "Left", Align::Right => "Right", Align::Justify => "Justify", Align::Top => "Top", Align::Bottom => "Bottom", Align::Center | Align::Middle => "Center" };
        let (tag, text) = match change {
            Change::Font(font) => ("font", Some(self.font(&font)?.to_string())),
            Change::Across(place) => ("horizontalAlignment", Some(align(place).into())),
            Change::Down(place) => ("verticalAlignment", Some(align(place).into())),
            Change::Wrap(is_on) => ("textPlacement", is_on.then(|| "Wrap".into())),
            Change::Back(value) => ("backColor", color(value)),
            Change::Fore(value) => ("textColor", color(value)),
            Change::Format(text) => ("format", Some(text).filter(|text| !text.is_empty()).map(|text| self.said(&text))),
            Change::Lines(sides) => return self.frame(row, column, sides),
        };
        self.restyle(row, column, |format, body, edits| set(body, format, tag, FORMAT, text.as_deref(), edits))
    }
    fn frame(&mut self, row: usize, column: usize, sides: [Option<bool>; 4]) -> R<()> {
        let line = if sides.contains(&Some(true)) { Some(self.line()?.to_string()) } else { None };
        self.restyle(row, column, |format, body, edits| {
            // one line for all sides is written as a whole
            let whole = child(format, "border").and_then(|node| node.text()).map(str::to_string);
            let now: Vec<Option<String>> = SIDES.iter().zip(sides).map(|(side, wish)| match wish {
                Some(true) => line.clone(),
                Some(false) => None,
                None => child(format, side).and_then(|node| node.text()).map(str::to_string).or(whole.clone()),
            }).collect();
            let is_whole = now[0].is_some() && now.iter().all(|side| *side == now[0]);
            let written: Vec<(&str, Option<&str>)> = std::iter::once(("border", now[0].as_deref().filter(|_| is_whole))).chain(SIDES.iter().zip(&now).map(|(side, line)| (*side, line.as_deref().filter(|_| !is_whole)))).collect();
            let old: Vec<N> = written.iter().filter_map(|(tag, _)| child(format, tag)).collect();
            let text: String = written.iter().filter_map(|(tag, line)| line.map(|line| format!("<{tag}>{line}</{tag}>"))).collect();
            match old.first() {
                // they stand side by side in the file
                Some(first) => edits.push((first.range().start..old.iter().map(|node| node.range().end).max().unwrap_or(first.range().end), text)),
                None if text.is_empty() => {}
                None => edits.push(child_at(body, format, "border", FORMAT, vec![text])),
            }
        })
    }

    // ---- joined cells ----

    /// Cells of an area become one; what was joined inside of it is joined no more.
    pub fn merge(&mut self, area: [usize; 4]) -> R<()> {
        let [top, left, bottom, right] = area;
        if (top, left) == (bottom, right) { return Err(t!("Выделите несколько ячеек").into()) }
        self.step(|draft| {
            draft.split_in(area)?;
            draft.own_cell(top, left)?;
            draft.own_cell(bottom, right)?;
            let (high, wide) = (bottom - top, right - left);
            let part = |tag: &str, size: usize| if size > 0 { format!("<{tag}>{size}</{tag}>") } else { String::new() };
            let piece = draft.piece(&format!("<merge><r>{top}</r><c>{left}</c>{}{}</merge>", part("h", high), part("w", wide)));
            draft.change(|root, body, edits| { edits.push(child_at(body, root, "merge", DOCUMENT, piece)); Ok(()) })
        })
    }
    pub fn split(&mut self, area: [usize; 4]) -> R<()> { self.step(|draft| draft.split_in(area)) }
    fn split_in(&mut self, [top, left, bottom, right]: [usize; 4]) -> R<()> {
        self.change(|root, body, edits| {
            let size = |node, tag| number(node, tag).unwrap_or(0).max(0) as usize;
            for merge in all(root, "merge").filter(|merge| number(*merge, "r").is_some_and(|row| row >= 0) && number(*merge, "c").is_some_and(|column| column >= 0)) {
                let (row, column) = (size(merge, "r"), size(merge, "c"));
                if row <= bottom && row + size(merge, "h") >= top && column <= right && column + size(merge, "w") >= left { edits.push(away(body, merge)) }
            }
            Ok(())
        })
    }

    // ---- areas with names ----

    /// `ПолучитьОбласть("Строка")`: a name of rows, of columns or of a rectangle.
    pub fn name_area(&mut self, name: &str, area: Area) -> R<()> {
        good_name(name)?;
        let ((top, bottom), (left, right)) = (area.rows.map_or((-1, -1), |rows| (rows.0 as i64, rows.1 as i64)), area.cols.map_or((-1, -1), |columns| (columns.0 as i64, columns.1 as i64)));
        let kind = match (area.rows, area.cols) { (Some(_), None) => "Rows", (None, Some(_)) => "Columns", _ => "Rectangle" };
        let place = format!("<area><type>{kind}</type><beginRow>{top}</beginRow><endRow>{bottom}</endRow><beginColumn>{left}</beginColumn><endColumn>{right}</endColumn></area>");
        let piece = self.piece(&format!("<namedItem xsi:type=\"NamedItemCells\"><name>{name}</name>{place}</namedItem>"));
        self.step(|draft| {
            if let Some(row) = area.rows.map(|rows| rows.1) { if draft.look(|root, _| number(root, "height").unwrap_or(0) <= row as i64)? { draft.own_row(row)? } }
            draft.change(|root, body, edits| {
                match all(root, "namedItem").find(|item| txt(*item, "name").to_lowercase() == name.to_lowercase()) {
                    Some(old) => match child(old, "area") { Some(old) => edits.push((old.range(), place)), None => return Err(t!("Имя «{name}» уже есть", name)) },
                    None => edits.push(child_at(body, root, "namedItem", DOCUMENT, piece)),
                }
                Ok(())
            })
        })
    }
    pub fn rename_area(&mut self, old: &str, new: &str) -> R<()> {
        good_name(new)?;
        self.step(|draft| draft.change(|root, _, edits| {
            let named = |name: &str| all(root, "namedItem").find(|item| txt(*item, "name").to_lowercase() == name.to_lowercase());
            if named(new).is_some_and(|_| old.to_lowercase() != new.to_lowercase()) { return Err(t!("Имя «{name}» уже есть", name = new)) }
            let item = named(old).and_then(|item| child(item, "name")).ok_or_else(|| t!("Области «{name}» уже нет", name = old))?;
            edits.push((item.range(), format!("<name>{new}</name>")));
            Ok(())
        }))
    }
    /// The name goes, the cells stay.
    pub fn forget_area(&mut self, name: &str) -> R<()> {
        self.step(|draft| draft.change(|root, body, edits| {
            let item = all(root, "namedItem").find(|item| txt(*item, "name").to_lowercase() == name.to_lowercase()).ok_or_else(|| t!("Области «{name}» уже нет", name))?;
            edits.push(away(body, item));
            Ok(())
        }))
    }

    // ---- rows and columns ----

    /// Empty rows or columns before a place; names and joined cells around it grow.
    pub fn insert(&mut self, axis: Axis, at: usize, count: usize) -> R<()> {
        self.step(|draft| {
            draft.alone(axis, at)?;
            draft.moved(axis, at, count as i64)
        })
    }
    /// Rows or columns go with all that stands in them.
    pub fn remove(&mut self, axis: Axis, from: usize, till: usize) -> R<()> {
        self.step(|draft| {
            let size = draft.size()?;
            if from == 0 && till + 1 >= if axis == Axis::Rows { size.0 } else { size.1 } { return Err(t!("В макете должна остаться хотя бы одна строка и колонка").into()) }
            draft.alone(axis, from)?;
            draft.alone(axis, till + 1)?;
            draft.change(|root, body, edits| {
                let within = |at: usize| (from..=till).contains(&at);
                match axis {
                    Axis::Rows => all(root, "rowsItem").filter(|item| within(stretch(*item).0)).for_each(|item| edits.push(away(body, item))),
                    Axis::Columns => {
                        if let Some(main) = main_columns(root) { all(main, "columnsItem").filter(|item| within(stretch(*item).0)).for_each(|item| edits.push(away(body, item))) }
                        for row in main_rows(root) { cells(row).into_iter().filter(|cell| within(cell.0)).for_each(|(_, cell)| edits.push(away(body, cell))) }
                    }
                }
                Ok(())
            })?;
            draft.moved(axis, till + 1, -((till + 1 - from) as i64))
        })
    }
    /// Rows and columns that there are.
    pub fn size(&self) -> R<(usize, usize)> {
        self.look(|root, _| (number(root, "height").unwrap_or(0).max(0) as usize, main_columns(root).and_then(|main| number(main, "size")).unwrap_or(0).max(0) as usize))
    }
    /// No item of the file lies on both sides of a place; cells say their columns themselves.
    fn alone(&mut self, axis: Axis, at: usize) -> R<()> {
        match axis {
            Axis::Rows => {
                let is_split = self.look(|root, _| all(root, "rowsItem").map(stretch).any(|(from, till)| from < at && at <= till))?;
                if is_split { self.own_row(at)? }
                Ok(())
            }
            Axis::Columns => {
                self.own_column(at, false)?;
                self.change(|root, _, edits| {
                    for (column, cell) in main_rows(root).flat_map(cells).filter(|(_, cell)| child(*cell, "i").is_none()) {
                        let place = cell.first_element_child().map_or(cell.range().start, |first| first.range().start);
                        edits.push((place..place, format!("<i>{column}</i>")));
                    }
                    Ok(())
                })
            }
        }
    }
    /// The column has an item of its own. `is_new`: also when nothing is said about it.
    fn own_column(&mut self, column: usize, is_new: bool) -> R<()> {
        if is_new && self.look(|root, _| main_columns(root).is_none())? {
            let piece = self.piece(&format!("<columns><size>{}</size></columns>", column + 1));
            self.change(|root, body, edits| { edits.push(child_at(body, root, "columns", DOCUMENT, piece)); Ok(()) })?;
        }
        let fresh = self.piece(&format!("<columnsItem><index>{column}</index><column><formatIndex>0</formatIndex></column></columnsItem>"));
        self.change(|root, body, edits| {
            let Some(main) = main_columns(root) else { return Ok(()) };
            let mut before = None;
            for item in all(main, "columnsItem") {
                let (from, till) = stretch(item);
                if from > column { break }
                before = Some(item);
                if till < column { continue }
                if from == till { return Ok(()) }
                let inner = child(item, "column").map(|own| body[own.range()].to_string()).unwrap_or_default();
                let part = |from: usize, till: usize| format!("<columnsItem><index>{from}</index>{}{inner}</columnsItem>", if till > from { format!("<indexTo>{till}</indexTo>") } else { String::new() });
                let parts = [(from, column.wrapping_sub(1), from < column), (column, column, true), (column + 1, till, column < till)];
                edits.push((item.range(), parts.into_iter().filter(|part| part.2).map(|(from, till, _)| part(from, till)).collect()));
                return Ok(())
            }
            if !is_new { return Ok(()) }
            match before {
                Some(item) => { let tabs = crate::form_draft::indent(body, item.range().start); edits.push((item.range().end..item.range().end, if tabs.is_empty() { fresh.concat() } else { format!("{}{tabs}{}", ends(body), fresh.join(tabs)) })) }
                None => match all(main, "columnsItem").next() {
                    Some(first) => edits.push((first.range().start..first.range().start, fresh.concat())),
                    None => edits.push(child_at(body, main, "columnsItem", "id size columnsItem", fresh)),
                },
            }
            if number(main, "size").unwrap_or(0) <= column as i64 { set(body, main, "size", "id size columnsItem", Some(&(column + 1).to_string()), edits) }
            Ok(())
        })
    }
    /// Everything from a place on gets other numbers.
    fn moved(&mut self, axis: Axis, at: usize, by: i64) -> R<()> {
        let gone = (-by).max(0);
        self.change(|root, body, edits| {
            let at = at as i64;
            // the first line of something, its last one: what has lost its end ends before the gap
            let begin = |own: i64| if own >= at { own + by } else if gone > 0 && own >= at - gone { at - gone } else { own };
            let end = |own: i64| if own >= at { own + by } else if gone > 0 && own >= at - gone { at - gone - 1 } else { own };
            let mut put = |node: N, tag: &str, new: i64| if let Some(own) = child(node, tag).filter(|own| own.text().and_then(|text| text.trim().parse::<i64>().ok()) != Some(new)) { edits.push((own.range(), format!("<{tag}>{new}</{tag}>"))) };
            let mut lost: Vec<Range<usize>> = vec![];
            let index = |item: N, put: &mut dyn FnMut(N, &str, i64)| for tag in ["index", "indexTo"] { if let Some(own) = number(item, tag) { put(item, tag, begin(own)) } };
            match axis {
                Axis::Rows => {
                    all(root, "rowsItem").for_each(|item| index(item, &mut put));
                    for tag in ["height", "vgRows"] { if let Some(own) = number(root, tag) { put(root, tag, (own + by).max(0)) } }
                }
                Axis::Columns => {
                    if let Some(main) = main_columns(root) {
                        all(main, "columnsItem").for_each(|item| index(item, &mut put));
                        put(main, "size", (number(main, "size").unwrap_or(0) + by).max(0));
                    }
                    for (column, cell) in main_rows(root).flat_map(cells) { put(cell, "i", begin(column as i64)) }
                }
            }
            let (first, size) = if axis == Axis::Rows { ("r", "h") } else { ("c", "w") };
            for merge in all(root, "merge") {
                let Some(from) = number(merge, first).filter(|own| *own >= 0) else { continue };
                let till = from + number(merge, size).unwrap_or(0);
                let (from, till) = (begin(from), end(till));
                let other = number(merge, if axis == Axis::Rows { "w" } else { "h" }).unwrap_or(0);
                if till < from || till == from && other == 0 { lost.push(merge.range()); continue }
                put(merge, first, from);
                put(merge, size, till - from);
            }
            let (from_tag, till_tag) = axis.ends();
            let named = all(root, "namedItem").filter_map(|item| child(item, "area").map(|area| (item, area)));
            for (item, area) in named.chain(all(root, "drawing").map(|item| (item, item))).chain(all(root, "printArea").map(|item| (item, item))) {
                let (Some(from), Some(till)) = (number(area, from_tag).filter(|own| *own >= 0), number(area, till_tag).filter(|own| *own >= 0)) else { continue };
                // columns of a set of its own do not move with the main ones
                if axis == Axis::Columns && child(area, "columnsID").is_some() { continue }
                // the platform may write the last one first
                let is_turned = till < from;
                let (from, till) = (begin(from.min(till)), end(from.max(till)));
                if till < from { lost.push(item.range()); continue }
                let (from, till) = if is_turned { (till, from) } else { (from, till) };
                put(area, from_tag, from);
                put(area, till_tag, till);
            }
            edits.retain(|edit| !lost.iter().any(|range| range.contains(&edit.0.start)));
            edits.extend(root.children().filter(|node| lost.contains(&node.range())).map(|node| away(body, node)));
            Ok(())
        })
    }
    /// The width of columns in the numbers of the file; `None`: the usual one.
    pub fn set_width(&mut self, from: usize, till: usize, width: Option<u32>) -> R<()> {
        self.step(|draft| {
            for column in from..=till {
                draft.own_column(column, true)?;
                let format = draft.look(|root, _| column_of(root, column).and_then(|own| number(own, "formatIndex")).unwrap_or(0))?;
                let new = draft.format_like(format, |format, body, edits| set(body, format, "width", FORMAT, width.map(|width| width.to_string()).as_deref(), edits))?;
                draft.change(|root, body, edits| { if let Some(own) = column_of(root, column) { set(body, own, "formatIndex", "formatIndex", Some(&new.to_string()), edits) } Ok(()) })?;
            }
            Ok(())
        })
    }
    /// The height of rows; `None`: as their text needs.
    pub fn set_height(&mut self, from: usize, till: usize, height: Option<u32>) -> R<()> {
        self.step(|draft| {
            for row in from..=till {
                draft.own_row(row)?;
                let format = draft.look(|root, _| row_of(root, row).ok().and_then(|own| number(own, "formatIndex")).unwrap_or(0))?;
                let new = draft.format_like(format, |format, body, edits| set(body, format, "height", FORMAT, height.map(|height| height.to_string()).as_deref(), edits))?;
                draft.change(|root, body, edits| { set(body, row_of(root, row)?, "formatIndex", ROW, (new > 0).then(|| new.to_string()).as_deref(), edits); Ok(()) })?;
            }
            Ok(())
        })
    }

    /// The page lies on its side or stands; `printSettings` of the template says so.
    pub fn turn(&mut self, is_wide: bool) -> R<()> {
        let way = if is_wide { "Landscape" } else { "Portrait" };
        let blank = self.piece(&format!("<printSettings><pageOrientation>{way}</pageOrientation></printSettings>"));
        self.step(|draft| draft.change(|root, body, edits| {
            match child(root, "printSettings") {
                Some(settings) => set(body, settings, "pageOrientation", PRINTING, Some(way), edits),
                None => edits.push(child_at(body, root, "printSettings", DOCUMENT, blank)),
            }
            Ok(())
        }))
    }

    // ---- pictures ----

    /// A picture from a file over an area; its name is returned.
    pub fn put_picture(&mut self, area: [usize; 4], bytes: &[u8]) -> R<String> {
        crate::picture::Image::new(bytes.to_vec())?;
        let [top, left, bottom, right] = area;
        self.step(|draft| {
            draft.own_cell(bottom, right)?;
            let (drawing, picture, order) = draft.look(|root, _| {
                let most = |tag: &'static str, part: &str, none: i64| all(root, tag).filter_map(|node| number(node, part)).max().unwrap_or(none) + 1;
                (most("drawing", "id", 0), most("picture", "index", -1), most("drawing", "zOrder", 0))
            })?;
            let format = draft.format_like(0, |format, body, edits| set(body, format, "textPlacement", FORMAT, Some("Auto"), edits))?;
            let name = format!("Рисунок{drawing}");
            let shape = draft.piece(&format!("<drawing><drawingType>Picture</drawingType><id>{drawing}</id><formatIndex>{format}</formatIndex><beginRow>{top}</beginRow><beginRowOffset>0</beginRowOffset><endRow>{}</endRow><endRowOffset>0</endRowOffset><beginColumn>{left}</beginColumn><beginColumnOffset>0</beginColumnOffset><endColumn>{}</endColumn><endColumnOffset>0</endColumnOffset><autoSize>false</autoSize><pictureSize>Proportionally</pictureSize><zOrder>{order}</zOrder><pictureIndex>{picture}</pictureIndex></drawing>", bottom + 1, right + 1));
            let label = draft.piece(&format!("<namedItem xsi:type=\"NamedItemDrawing\"><name>{name}</name><drawingID>{drawing}</drawingID></namedItem>"));
            let image = draft.piece(&format!("<picture><index>{picture}</index><picture>{}</picture></picture>", crate::picture::base64(bytes)));
            for (tag, piece) in [("drawing", shape), ("namedItem", label), ("picture", image)] { draft.change(|root, body, edits| { edits.push(child_at(body, root, tag, DOCUMENT, piece)); Ok(()) })? }
            Ok(name)
        })
    }
    /// A picture goes with its name; the image stays for others while one shows it.
    pub fn remove_picture(&mut self, name: &str) -> R<()> {
        self.step(|draft| draft.change(|root, body, edits| {
            let item = all(root, "namedItem").find(|item| txt(*item, "name") == name && child(*item, "drawingID").is_some());
            let id = item.and_then(|item| number(item, "drawingID")).or_else(|| name.strip_prefix("Рисунок")?.parse().ok());
            let drawing = all(root, "drawing").find(|node| number(*node, "id") == id && id.is_some()).ok_or_else(|| t!("Картинки «{name}» уже нет", name))?;
            edits.extend(item.map(|item| away(body, item)));
            edits.push(away(body, drawing));
            let index = number(drawing, "pictureIndex");
            // numbers of the others stay, so an image may only go from the end
            let last = all(root, "picture").last().filter(|last| number(*last, "index") == index && all(root, "drawing").filter(|node| number(*node, "pictureIndex") == index).count() == 1);
            edits.extend(last.map(|last| away(body, last)));
            Ok(())
        }))
    }
}
/// The set of columns that rows without a set of their own have.
fn main_columns<'a, 'b>(root: N<'a, 'b>) -> Option<N<'a, 'b>> { all(root, "columns").find(|set| child(*set, "id").is_none()) }
fn column_of<'a, 'b>(root: N<'a, 'b>, column: usize) -> Option<N<'a, 'b>> { all(main_columns(root)?, "columnsItem").find(|item| stretch(*item).0 == column).and_then(|item| child(item, "column")) }
fn main_rows<'a, 'b>(root: N<'a, 'b>) -> impl Iterator<Item = N<'a, 'b>> { all(root, "rowsItem").filter_map(|item| child(item, "row")).filter(|row| child(*row, "columnsID").is_none()) }
fn row_of<'a, 'b>(root: N<'a, 'b>, row: usize) -> R<N<'a, 'b>> {
    all(root, "rowsItem").find(|item| { let (from, till) = stretch(*item); (from..=till).contains(&row) }).and_then(|item| child(item, "row")).ok_or_else(|| t!("Строки {row} в макете нет", row = row + 1))
}
/// What a cell says: the inner `<c>`.
fn cell_of<'a, 'b>(root: N<'a, 'b>, row: usize, column: usize) -> R<N<'a, 'b>> {
    cells(row_of(root, row)?).into_iter().find(|cell| cell.0 == column).and_then(|cell| child(cell.1, "c")).ok_or_else(|| t!("Ячейки в макете нет").into())
}

/// How a cell is filled when this is typed into it: `<Товар>` is a parameter.
pub fn typed(text: &str) -> (Fill, &str) {
    let name = text.trim().strip_prefix('<').and_then(|text| text.strip_suffix('>'));
    match name.filter(|name| good_name(name).is_ok()) { Some(name) => (Fill::Param, name), None => (Fill::Text, text) }
}
/// A new template of an object, or a common one without it: its files and its line in the owner. The path of `Template.xml` is returned.
pub fn create(root: &Path, owner: Option<&Path>, name: &str, title: &str, lang: &str) -> R<std::path::PathBuf> {
    good_name(name)?;
    let folder = owner.map_or(root.join("CommonTemplates"), |owner| owner.with_extension("").join("Templates"));
    let head = folder.join(format!("{name}.xml"));
    if head.exists() { return Err(t!("Макет «{name}» уже есть", name)) }
    let (mut own, tag) = match owner { Some(owner) => (change::Draft::open(owner)?, "Template"), None => (change::Draft::open(&root.join("Configuration.xml"))?, "CommonTemplate") };
    own.insert(&[], tag, &format!("<{tag}>{name}</{tag}>"))?;
    let path = folder.join(name).join("Ext/Template.xml");
    let fail = |fault: std::io::Error| format!("{}: {fault}", path.display());
    std::fs::create_dir_all(path.parent().ok_or("Ext")?).map_err(fail)?;
    let synonym = change::synonym(lang, title);
    std::fs::write(&head, format!("{}\t<{tag} uuid=\"{}\">\n\t\t<Properties>\n\t\t\t<Name>{name}</Name>\n\t\t\t<Synonym>{synonym}</Synonym>\n\t\t\t<Comment/>\n\t\t\t<TemplateType>SpreadsheetDocument</TemplateType>\n\t\t</Properties>\n\t</{tag}>\n</MetaDataObject>\n", change::HEAD, change::fresh()?)).map_err(fail)?;
    let language = format!("<languageSettings>\n\t\t<currentLanguage>{lang}</currentLanguage>\n\t\t<defaultLanguage>{lang}</defaultLanguage>\n\t\t<languageInfo>\n\t\t\t<id>{lang}</id>\n\t\t\t<code>{lang}</code>\n\t\t\t<description>{lang}</description>\n\t\t</languageInfo>\n\t</languageSettings>");
    let rows: String = (0..10).map(|row| format!("\t<rowsItem>\n\t\t<index>{row}</index>\n\t\t<row>\n\t\t\t<empty>true</empty>\n\t\t</row>\n\t</rowsItem>\n")).collect();
    std::fs::write(&path, format!("\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{EMPTY}\n\t{language}\n\t<columns>\n\t\t<size>8</size>\n\t</columns>\n{rows}\t<templateMode>true</templateMode>\n\t<defaultFormatIndex>1</defaultFormatIndex>\n\t<height>10</height>\n\t<vgRows>10</vgRows>\n\t<format>\n\t\t<width>72</width>\n\t</format>\n</document>\n")).map_err(fail)?;
    own.save()?;
    Ok(path)
}
