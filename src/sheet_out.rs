//! A spreadsheet document as a file: HTML, XLSX, text; PDF is written by `pdf.rs`.
use crate::chart::{Anchor, Shape};
use crate::pages::Lay;
use crate::sheet::{Align, Cell, Data, Sheet, Style};
use crate::value::Value;
use std::fmt::Write;
use std::rc::Rc;

pub fn save(d: &Data, kind: &str) -> Result<Vec<u8>, String> {
    Ok(match kind {
        "HTML" | "HTM" | "HTML3" | "HTML4" | "HTML5" => html(d, "").into_bytes(),
        "XLSX" => xlsx(d),
        "TXT" | "ANSITXT" => text(d).into_bytes(),
        "PNG" => { let c = crate::pdf::canvas(&Sheet::new(d.clone()), None)?; crate::picture::to_png(c.width, c.height, &c.pixels) }
        "PDF" => return save_sheet(&Sheet::new(d.clone()), "PDF", ""),
        k => return Err(format!("Запись табличного документа в формате {k} пока не поддерживается. Есть PDF, PNG, HTML, XLSX и TXT")),
    })
}
/// The same for a document with its properties: pages depend on them, and the rows a person has folded stay hidden.
pub fn save_sheet(s: &Sheet, kind: &str, title: &str) -> Result<Vec<u8>, String> {
    if kind == "PDF" { return Ok(crate::pdf::write(&crate::pages::Paged::of(s, crate::pages::turned(s)), title)) }
    if kind == "PNG" { let c = crate::pdf::canvas(s, None)?; return Ok(crate::picture::to_png(c.width, c.height, &c.pixels)) }
    let folded = s.folded.borrow();
    if folded.is_empty() { return save(&s.data.borrow(), kind) }
    save(&hidden(&s.data.borrow(), &folded), kind)
}
/// The document with the rows under folded groups hidden: their height is 0.
pub fn hidden(d: &Data, folded: &std::collections::BTreeSet<usize>) -> Data {
    let lay = Lay::of(d, folded);
    let mut d = d.clone();
    for r in 0..d.rows.len() { if lay.high(r) <= 0.0 && d.rows[r].level.is_some() { d.rows[r].height = Some(0.0) } }
    d
}
pub(crate) fn esc(t: &str) -> String { t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }
/// A text for a part of an XLSX file: signs that XML does not know are left out.
pub(crate) fn clean(t: &str) -> String { esc(&t.chars().filter(|c| *c >= ' ' || matches!(c, '\n' | '\t')).collect::<String>()) }
pub(crate) fn hex(c: [u8; 3]) -> String { format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2]) }
pub fn text(d: &Data) -> String {
    let n = d.size().1;
    d.rows.iter().map(|r| (0..n).map(|c| r.cells.get(&c).map_or(String::new(), |x| x.text.replace(['\t', '\n'], " "))).collect::<Vec<_>>().join("\t").trim_end().to_string()).collect::<Vec<_>>().join("\n") + "\n"
}
const LOOK: &str = "table{border-collapse:collapse;table-layout:fixed;width:0}td{padding:1px 3px;overflow:visible;white-space:pre;vertical-align:bottom}.page{break-after:page}";
pub fn html(d: &Data, title: &str) -> String {
    let mut o = format!("<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"><title>{}</title><style>body{{font:8pt Arial,sans-serif;margin:8mm}}{LOOK}</style></head><body>\n", esc(title));
    tables(d, &mut o, None);
    o + "</body></html>\n"
}
/// Some rows of a document as one of its own: a page. `height`: of a row, in quarters of a point.
pub fn part(d: &Data, rows: &[usize], height: impl Fn(usize) -> f32) -> Data {
    let new = rows.iter().enumerate().map(|(k, r)| {
        let mut x = d.rows[*r].clone();
        (x.height, x.page) = (Some(height(*r)), false);
        // a joined cell loses the rows that are not here
        for c in x.cells.values_mut().filter(|c| c.span.1 > 0) { let last = *r + c.span.1; c.span.1 = rows[k + 1..].iter().take_while(|n| **n > *r && **n <= last).count() }
        x
    }).collect();
    Data { rows: new, names: vec![], width: d.width, pictures: crate::sheet::pictures_of_rows(d, rows), breaks: d.breaks.clone(), setup: vec![], from: d.from.clone() }
}
/// Pages of A4 for a browser, which prints them at once. `scale`: how big things are on paper.
pub fn paper(pages: &[&Data], title: &str, wide: bool, scale: f32) -> String {
    let (w, h, name) = if wide { (297, 210, "landscape") } else { (210, 297, "portrait") };
    let mut o = format!("<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"><title>{}</title><style>@page{{size:A4 {name};margin:0}}*{{print-color-adjust:exact;-webkit-print-color-adjust:exact}}body{{font:8pt Arial,sans-serif;margin:0;color:#000;background:#fff}}{LOOK}.sheet{{width:{w}mm;height:{h}mm;padding:12mm;box-sizing:border-box;position:relative;overflow:hidden;break-after:page}}.sheet:last-of-type{{break-after:auto}}.sheet>div{{zoom:{scale:.3}}}.no{{position:absolute;right:12mm;bottom:6mm}}</style></head><body>\n", esc(title));
    for (k, d) in pages.iter().enumerate() {
        o.push_str("<section class=\"sheet\"><div>");
        tables(d, &mut o, Some((wide, scale)));
        let _ = writeln!(o, "</div><span class=\"no\">{} из {}</span></section>", k + 1, pages.len());
    }
    o + "<script>addEventListener('load',()=>print())</script></body></html>\n"
}
/// `page`: whether it lies on its side and how big things are on it. Pages are cut by the heights of rows, so a chart takes there exactly the room it was given.
fn tables(d: &Data, o: &mut String, page: Option<(bool, f32)>) {
    let mut at = 0;
    let n = d.size().1;
    // pictures lie over the tables, where their cells are
    let pictures = d.pictures.iter().filter(|p| p.seen()).collect::<Vec<_>>();
    let mut deep = 0.0;
    if !pictures.is_empty() {
        let lay = Lay::of(d, &Default::default());
        o.push_str("<div style=\"position:relative\">");
        deep = (lay.deep(d) - lay.tops[lay.rows()]).max(0.0);
        for p in &pictures {
            if let Some(g) = &p.gantt {
                let q = lay.frame(p);
                let (w, h) = (q[2] - q[0], q[3] - q[1]);
                let _ = write!(o, "<div style=\"position:absolute;left:{:.1}px;top:{:.1}px\">", q[0], q[1]);
                svg(o, &g.draw(w, h), (w, h), 1.0, &g.title());
                o.push_str("</div>");
                continue
            }
            let Some(q) = p.frame(lay.frame(p)) else { continue };
            let _ = write!(o, "<img alt=\"{}\" src=\"{}\" style=\"position:absolute;left:{:.1}px;top:{:.1}px;width:{:.1}px;height:{:.1}px\">", esc(&p.name), p.image.as_ref().map(|i| i.data_url()).unwrap_or_default(), q[0], q[1], q[2] - q[0], q[3] - q[1]);
        }
    }
    while at < d.rows.len() {
        if let Some(c) = &d.rows[at].chart { 
            match page {
                None => o.push_str(&c.svg()),
                Some((wide, scale)) => {
                    let ((w, h), (up, down), k) = (crate::pages::plot(c, wide), crate::pages::AIR, 1.0 / scale);
                    let _ = write!(o, "<div style=\"padding:{:.2}px 0 {:.2}px\">", up * k, down * k);
                    svg(o, &c.draw(w, h), (w, h), k, &c.title);
                    o.push_str("</div>\n");
                }
            }
            at += 1;
            continue
        }
        // rows with the same columns are one table
        let cols = d.rows[at].cols.clone();
        let end = (at + 1..d.rows.len()).find(|r| *d.rows[*r].cols != *cols || d.rows[*r - 1].page || d.rows[*r].chart.is_some()).unwrap_or(d.rows.len());
        let _ = write!(o, "<table{}><colgroup>", if d.rows[end - 1].page { " class=\"page\"" } else { "" });
        for c in 0..n { let _ = write!(o, "<col style=\"width:{}px\">", (d.col(at, c) * 0.875).round()); }
        o.push_str("</colgroup>\n");
        let mut taken: Vec<(usize, usize, usize)> = vec![];
        for r in at..end {
            let row = &d.rows[r];
            if row.height == Some(0.0) { continue }
            let _ = write!(o, "<tr style=\"height:{}px\">", (row.height.unwrap_or(45.0) / 3.0).round());
            let mut c = 0;
            while c < n {
                if let Some(t) = taken.iter().find(|t| t.0 >= r && c >= t.1 && c <= t.2) { c = t.2 + 1; continue }
                let blank = Cell::default();
                let x = row.cells.get(&c).unwrap_or(&blank);
                if x.span.1 > 0 { taken.push(((r + x.span.1).min(end - 1), c, c + x.span.0)) }
                let _ = write!(o, "<td{}{} style=\"{}\">{}</td>", if x.span.0 > 0 { format!(" colspan=\"{}\"", x.span.0 + 1) } else { String::new() }, if x.span.1 > 0 { format!(" rowspan=\"{}\"", x.span.1 + 1) } else { String::new() }, css(&x.style, matches!(x.value, Some(Value::Num(_)))), esc(&x.text));
                c += 1 + x.span.0;
            }
            o.push_str("</tr>\n");
        }
        o.push_str("</table>\n");
        at = end;
    }
    // a drawing may go on under the last row
    if deep > 0.0 { let _ = write!(o, "<div style=\"height:{deep:.1}px\"></div>"); }
    if !pictures.is_empty() { o.push_str("</div>\n") }
}
/// Shapes of a chart for a browser. `k`: how much bigger than their own pixels.
pub(crate) fn svg(o: &mut String, shapes: &[Shape], (w, h): (f32, f32), k: f32, title: &str) {
    let rgb = |c: &[u8; 3]| format!("#{}", hex(*c));
    let name = |t: &str| if t.is_empty() { String::new() } else { format!("<title>{}</title>", esc(t)) };
    let list = |p: &[(f32, f32)]| p.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect::<Vec<_>>().join(" ");
    let _ = writeln!(o, "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{:.2}\" height=\"{:.2}\" viewBox=\"0 0 {w} {h}\" role=\"img\" aria-label=\"{}\" style=\"display:block;overflow:visible;font-family:Arial,sans-serif\">", w * k, h * k, esc(title));
    for s in shapes {
        let _ = match s {
            Shape::Rect { x, y, w, h, fill, round, tip } if *round == [round[0]; 4] => writeln!(o, "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" rx=\"{:.1}\" fill=\"{}\">{}</rect>", round[0], rgb(fill), name(tip)),
            Shape::Rect { x, y, w, h, fill, round: [a, b, c, d], tip } => writeln!(o, "<path d=\"M{:.1} {y:.1}H{:.1}q{b:.1} 0 {b:.1} {b:.1}V{:.1}q0 {c:.1} {:.1} {c:.1}H{:.1}q{:.1} 0 {:.1} {:.1}V{:.1}q0 {:.1} {a:.1} {:.1}z\" fill=\"{}\">{}</path>", x + a, x + w - b, y + h - c, -c, x + d, -d, -d, -d, y + a, -a, -a, rgb(fill), name(tip)),
            Shape::Line { points, color, width, .. } => writeln!(o, "<polyline points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{width}\" stroke-linejoin=\"round\"/>", list(points), rgb(color)),
            Shape::Area { points, fill, alpha, .. } => writeln!(o, "<polygon points=\"{}\" fill=\"{}\" fill-opacity=\"{alpha}\"/>", list(points), rgb(fill)),
            Shape::Dot { x, y, r, fill, tip } => writeln!(o, "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{r}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\">{}</circle>", rgb(fill), if *r < 3.0 { rgb(fill) } else { "#FFFFFF".into() }, name(tip)),
            // an arc cannot end where it begins
            Shape::Slice { x, y, r, from, to, fill, tip } if to - from > 0.9999 => writeln!(o, "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{r:.1}\" fill=\"{}\">{}</circle>", rgb(fill), name(tip)),
            Shape::Slice { x, y, r, from, to, fill, tip } => {
                let (c, a, b) = crate::pages::wedge(*r, *from, *to);
                let at = |a: f32| format!("{:.2} {:.2}", x + a.sin() * r, y - a.cos() * r);
                writeln!(o, "<path d=\"M{:.2} {:.2}L{}A{r:.2} {r:.2} 0 {} 1 {}Z\" fill=\"{}\">{}</path>", x + c.0, y + c.1, at(a), (b - a > std::f32::consts::PI) as u8, at(b), rgb(fill), name(tip))
            }
            Shape::Text { x, y, text, size, bold, anchor, color, .. } => writeln!(o, "<text x=\"{x:.1}\" y=\"{y:.1}\" font-size=\"{size}\"{}{} fill=\"{}\">{}</text>", if *bold { " font-weight=\"bold\"" } else { "" }, match anchor { Anchor::Start => "", Anchor::Middle => " text-anchor=\"middle\"", Anchor::End => " text-anchor=\"end\"" }, rgb(color), esc(text)),
        };
    }
    o.push_str("</svg>");
}
fn css(s: &Rc<Style>, number: bool) -> String {
    let mut o = String::new();
    if let Some(f) = &s.font { let _ = write!(o, "font:{}{}{}pt '{}',sans-serif;", if f.italic { "italic " } else { "" }, if f.bold { "bold " } else { "" }, f.size, f.name.replace(['\'', '"', ';', '<', '>'], "")); if f.under { o.push_str("text-decoration:underline;") } }
    for (w, n) in s.border.iter().zip(["left", "top", "right", "bottom"]) { if let Some(w @ 1..) = w { let _ = write!(o, "border-{n}:{w}px solid #000;"); } }
    match s.across { Some(Align::Center) => o.push_str("text-align:center;"), Some(Align::Right) => o.push_str("text-align:right;"), Some(Align::Justify) => o.push_str("text-align:justify;"), None if number => o.push_str("text-align:right;"), _ => {} }
    match s.down { Some(Align::Middle) => o.push_str("vertical-align:middle;"), Some(Align::Top) => o.push_str("vertical-align:top;"), _ => {} }
    if let Some(c) = s.back { let _ = write!(o, "background:#{};", hex(c)); }
    if let Some(c) = s.fore { let _ = write!(o, "color:#{};", hex(c)); }
    if s.indent > 0 { let _ = write!(o, "padding-left:{}px;", 3 + s.indent as u32 * 8); }
    if s.wrap { o.push_str("white-space:pre-wrap;") }
    if s.cut { o.push_str("overflow:hidden;") }
    if s.turned { o.push_str("writing-mode:vertical-rl;transform:rotate(180deg);") }
    o
}

fn number_of(x: Option<&Cell>) -> Option<&rust_decimal::Decimal> { x.and_then(|x| match &x.value { Some(Value::Num(n)) if !x.text.is_empty() => Some(n), _ => None }) }
/// The name of a cell: `B3`.
pub(crate) fn place(r: usize, c: usize) -> String { let (mut n, mut s) = (c + 1, String::new()); while n > 0 { s.insert(0, (b'A' + ((n - 1) % 26) as u8) as char); n = (n - 1) / 26 } format!("{s}{}", r + 1) }
fn xlsx(d: &Data) -> Vec<u8> {
    let (roomy, places) = crate::sheet_chart::roomy(d);
    let d = &*roomy;
    const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
    const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    // Excel wants each font, fill, border and their set once
    let once = |v: &mut Vec<String>, x: String| v.iter().position(|y| *y == x).unwrap_or_else(|| { v.push(x); v.len() - 1 });
    let (mut fonts, mut fills, mut lines, mut sets) = (vec!["<font><sz val=\"8\"/><name val=\"Arial\"/></font>".to_string()], vec!["<fill><patternFill patternType=\"none\"/></fill>".to_string(), "<fill><patternFill patternType=\"gray125\"/></fill>".to_string()], vec!["<border><left/><right/><top/><bottom/><diagonal/></border>".to_string()], vec!["<xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/>".to_string()]);
    let (mut rows, mut merges) = (String::new(), vec![]);
    // groups of rows are an outline, the header of a group above it
    let deepest = d.rows.iter().filter_map(|r| r.level).max().unwrap_or(0).min(7);
    for (r, row) in d.rows.iter().enumerate() {
        let _ = write!(rows, "<row r=\"{}\"{}{}>", r + 1, match row.height { Some(0.0) => " hidden=\"1\"".to_string(), Some(h) => format!(" ht=\"{}\" customHeight=\"1\"", h / 4.0), None => String::new() }, match row.level { Some(l @ 1..) => format!(" outlineLevel=\"{}\"", l.min(7)), _ => String::new() });
        // borders of joined cells are drawn on each of them
        let mut cells: std::collections::BTreeMap<usize, (Option<&Cell>, &Rc<Style>)> = row.cells.iter().map(|(c, x)| (*c, (Some(x), &x.style))).collect();
        for y in r.saturating_sub(60)..=r { for (c, x) in &d.rows[y].cells { if x.span != (0, 0) && y + x.span.1 >= r { for k in *c..=c + x.span.0 { if (y, k) != (r, *c) { cells.entry(k).or_insert((None, &x.style)); } } } } }
        for (c, (x, s)) in cells {
            if let Some(x) = x { if x.span != (0, 0) { merges.push(format!("<mergeCell ref=\"{}:{}\"/>", place(r, c), place(r + x.span.1, c + x.span.0))) } }
            let f = s.font.clone().unwrap_or_default();
            let font = once(&mut fonts, format!("<font>{}{}{}<sz val=\"{}\"/>{}<name val=\"{}\"/></font>", if f.bold { "<b/>" } else { "" }, if f.italic { "<i/>" } else { "" }, if f.under { "<u/>" } else { "" }, f.size, s.fore.map_or(String::new(), |c| format!("<color rgb=\"FF{}\"/>", hex(c))), esc(&f.name)));
            let fill = s.back.map_or(0, |c| once(&mut fills, format!("<fill><patternFill patternType=\"solid\"><fgColor rgb=\"FF{}\"/></patternFill></fill>", hex(c))));
            let side = |n: &str, w: Option<u8>| match w { Some(1) => format!("<{n} style=\"thin\"><color auto=\"1\"/></{n}>"), Some(2..) => format!("<{n} style=\"medium\"><color auto=\"1\"/></{n}>"), _ => format!("<{n}/>") };
            let line = once(&mut lines, format!("<border>{}{}{}{}<diagonal/></border>", side("left", s.border[0]), side("right", s.border[2]), side("top", s.border[1]), side("bottom", s.border[3])));
            let across = match s.across { None | Some(Align::Left) if s.indent > 0 && number_of(x).is_none() => &*format!(" horizontal=\"left\" indent=\"{}\"", s.indent), Some(Align::Left) => " horizontal=\"left\"", Some(Align::Center) => " horizontal=\"center\"", Some(Align::Right) => " horizontal=\"right\"", Some(Align::Justify) => " horizontal=\"justify\"", _ => "" };
            let down = match s.down { Some(Align::Middle) => " vertical=\"center\"", Some(Align::Top) => " vertical=\"top\"", _ => "" };
            let number = number_of(x);
            // a number keeps the digits after the point its text has
            let digits = number.and_then(|_| x?.text.rsplit_once(',')).map_or(0, |t| t.1.chars().take_while(char::is_ascii_digit).count());
            let set = once(&mut sets, format!("<xf numFmtId=\"{}\" fontId=\"{font}\" fillId=\"{fill}\" borderId=\"{line}\" xfId=\"0\" applyNumberFormat=\"1\" applyFont=\"1\" applyFill=\"1\" applyBorder=\"1\" applyAlignment=\"1\"><alignment{across}{down}{}{}/></xf>", match (number, digits) { (None, _) => 0, (_, 0) => 3, (_, 2) => 4, _ => 0 }, if s.wrap { " wrapText=\"1\"" } else { "" }, if s.turned { " textRotation=\"90\"" } else { "" }));
            let at = place(r, c);
            let _ = match (number, x) {
                (Some(n), _) => write!(rows, "<c r=\"{at}\" s=\"{set}\"><v>{n}</v></c>"),
                (_, Some(x)) if !x.text.is_empty() => write!(rows, "<c r=\"{at}\" s=\"{set}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", clean(&x.text)),
                _ => write!(rows, "<c r=\"{at}\" s=\"{set}\"/>"),
            };
        }
        rows.push_str("</row>");
    }
    // one set of widths for the whole sheet: of the row that has the most columns
    let wide = (0..d.rows.len()).max_by_key(|r| d.rows[*r].cols.len()).unwrap_or(0);
    let cols: String = (0..d.size().1).map(|c| format!("<col min=\"{0}\" max=\"{0}\" width=\"{1}\" customWidth=\"1\"/>", c + 1, d.col(wide, c) / 8.0 * 1.17)).collect();
    let outline = if deepest > 0 { format!("<sheetPr><outlinePr summaryBelow=\"0\"/></sheetPr><sheetFormatPr defaultRowHeight=\"15\" outlineLevelRow=\"{deepest}\"/>") } else { String::new() };
    const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const PACK: &str = "http://schemas.openxmlformats.org/package/2006";
    // pictures and charts: a drawing part anchored to cells, the files beside it
    let pictures: Vec<&crate::picture::Picture> = d.pictures.iter().filter(|p| p.seen()).collect();
    let drawn = !pictures.is_empty() || !places.is_empty();
    let mut charts = crate::sheet_chart::Charts::default();
    let mut files: Vec<(String, Vec<u8>)> = vec![];
    let mut types = String::new();
    if drawn {
        let lay = Lay::of(d, &Default::default());
        let (mut anchors, mut rels) = (String::new(), String::new());
        // a pixel is 9525 EMU
        let emu = |x: f32| (x.max(0.0) * 9525.0).round() as i64;
        let corner = |t: &str, c: usize, r: usize, dx: f32, dy: f32| format!("<xdr:{t}><xdr:col>{c}</xdr:col><xdr:colOff>{}</xdr:colOff><xdr:row>{r}</xdr:row><xdr:rowOff>{}</xdr:rowOff></xdr:{t}>", emu(dx), emu(dy));
        let frame = |id: usize, name: &str| format!("<xdr:graphicFrame macro=\"\"><xdr:nvGraphicFramePr><xdr:cNvPr id=\"{}\" name=\"{}\"/><xdr:cNvGraphicFramePr/></xdr:nvGraphicFramePr><xdr:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/></xdr:xfrm><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/chart\"><c:chart xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" r:id=\"rId{id}\"/></a:graphicData></a:graphic></xdr:graphicFrame>", id + 1, clean(name));
        let mut id = 0;
        for p in &pictures {
            // where the image itself lies, as cells with offsets
            let mut at = (*p).clone();
            let q = lay.frame(p);
            if let Some(q) = p.frame(q) { lay.anchor(&mut at, q) }
            // a kind of chart that Excel has not is a picture there, two dots in a pixel
            let (body, ext) = match (&p.gantt, &p.image) {
                (Some(crate::placed::Placed::Chart(b)), _) => { charts.add(&b.chart(), b.back()); (None, "") }
                (Some(g), _) => {
                    let (w, h) = (q[2] - q[0], q[3] - q[1]);
                    if w < 1.0 || h < 1.0 { continue }
                    let c = crate::pdf::shapes(&g.draw(w, h), w, h, 2.0);
                    (Some(crate::picture::to_png(c.width, c.height, &c.pixels)), "png")
                }
                (None, Some(i)) => (Some(i.bytes.clone()), if i.kind == crate::picture::Kind::Png { "png" } else { "jpeg" }),
                (None, None) => continue,
            };
            id += 1;
            let _ = write!(anchors, "<xdr:twoCellAnchor editAs=\"oneCell\">{}{}", corner("from", at.cols.0, at.rows.0, at.offset[0], at.offset[1]), corner("to", at.cols.1, at.rows.1, at.offset[2], at.offset[3]));
            if let Some(bytes) = body {
                let _ = write!(anchors, "<xdr:pic><xdr:nvPicPr><xdr:cNvPr id=\"{}\" name=\"{}\"/><xdr:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></xdr:cNvPicPr></xdr:nvPicPr><xdr:blipFill><a:blip r:embed=\"rId{id}\"/><a:stretch><a:fillRect/></a:stretch></xdr:blipFill><xdr:spPr><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></xdr:spPr></xdr:pic>", id + 1, clean(&p.name));
                let _ = write!(rels, "<Relationship Id=\"rId{id}\" Type=\"{REL}/image\" Target=\"../media/image{id}.{ext}\"/>");
                files.push((format!("xl/media/image{id}.{ext}"), bytes));
            } else {
                anchors.push_str(&frame(id, &p.name));
                let _ = write!(rels, "<Relationship Id=\"rId{id}\" Type=\"{REL}/chart\" Target=\"../charts/chart{}.xml\"/>", charts.parts.len());
            }
            anchors.push_str("<xdr:clientData/></xdr:twoCellAnchor>");
        }
        for (r, w, h) in &places {
            let Some(c) = &d.rows[*r].chart else { continue };
            charts.add(c, None);
            id += 1;
            let _ = write!(anchors, "<xdr:oneCellAnchor>{}<xdr:ext cx=\"{}\" cy=\"{}\"/>{}<xdr:clientData/></xdr:oneCellAnchor>", corner("from", 0, *r, 0.0, crate::pages::AIR.0), emu(*w), emu(*h), frame(id, &format!("Диаграмма{}", charts.parts.len())));
            let _ = write!(rels, "<Relationship Id=\"rId{id}\" Type=\"{REL}/chart\" Target=\"../charts/chart{}.xml\"/>", charts.parts.len());
        }
        files.push(("xl/drawings/drawing1.xml".into(), format!("{HEAD}<xdr:wsDr xmlns:xdr=\"http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"{REL}\">{anchors}</xdr:wsDr>").into_bytes()));
        files.push(("xl/drawings/_rels/drawing1.xml.rels".into(), format!("{HEAD}<Relationships xmlns=\"{PACK}/relationships\">{rels}</Relationships>").into_bytes()));
        files.push(("xl/worksheets/_rels/sheet1.xml.rels".into(), format!("{HEAD}<Relationships xmlns=\"{PACK}/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/drawing\" Target=\"../drawings/drawing1.xml\"/></Relationships>").into_bytes()));
        types = "<Default Extension=\"png\" ContentType=\"image/png\"/><Default Extension=\"jpeg\" ContentType=\"image/jpeg\"/><Override PartName=\"/xl/drawings/drawing1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.drawing+xml\"/>".into();
    }
    // the numbers of the charts are on a hidden sheet
    let (mut more, mut more_rel) = (String::new(), String::new());
    if !charts.parts.is_empty() {
        for (k, x) in charts.parts.iter().enumerate() {
            files.push((format!("xl/charts/chart{}.xml", k + 1), format!("{HEAD}{x}").into_bytes()));
            let _ = write!(types, "<Override PartName=\"/xl/charts/chart{}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.drawingml.chart+xml\"/>", k + 1);
        }
        files.push(("xl/worksheets/sheet2.xml".into(), format!("{HEAD}<worksheet xmlns=\"{MAIN}\"><sheetData>{}</sheetData></worksheet>", charts.data()).into_bytes()));
        types.push_str("<Override PartName=\"/xl/worksheets/sheet2.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>");
        more = format!("<sheet name=\"{}\" sheetId=\"2\" state=\"hidden\" r:id=\"rId3\"/>", crate::sheet_chart::Charts::SHEET);
        more_rel = format!("<Relationship Id=\"rId3\" Type=\"{REL}/worksheet\" Target=\"worksheets/sheet2.xml\"/>");
    }
    let sheet = format!("{HEAD}<worksheet xmlns=\"{MAIN}\" xmlns:r=\"{REL}\">{outline}{}<sheetData>{rows}</sheetData>{}{}</worksheet>", if cols.is_empty() { String::new() } else { format!("<cols>{cols}</cols>") }, if merges.is_empty() { String::new() } else { format!("<mergeCells count=\"{}\">{}</mergeCells>", merges.len(), merges.concat()) }, if drawn { "<drawing r:id=\"rId1\"/>" } else { "" });
    let list = |n: &str, v: &[String]| format!("<{n} count=\"{}\">{}</{n}>", v.len(), v.concat());
    let styles = format!("{HEAD}<styleSheet xmlns=\"{MAIN}\">{}{}{}<cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs>{}<cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles></styleSheet>", list("fonts", &fonts), list("fills", &fills), list("borders", &lines), list("cellXfs", &sets));
    let mut all: Vec<(String, Vec<u8>)> = vec![
        ("[Content_Types].xml".into(), format!("{HEAD}<Types xmlns=\"{PACK}/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/>{types}<Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/></Types>").into_bytes()),
        ("_rels/.rels".into(), format!("{HEAD}<Relationships xmlns=\"{PACK}/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>").into_bytes()),
        ("xl/workbook.xml".into(), format!("{HEAD}<workbook xmlns=\"{MAIN}\" xmlns:r=\"{REL}\"><sheets><sheet name=\"Лист1\" sheetId=\"1\" r:id=\"rId1\"/>{more}</sheets></workbook>").into_bytes()),
        ("xl/_rels/workbook.xml.rels".into(), format!("{HEAD}<Relationships xmlns=\"{PACK}/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/worksheet\" Target=\"worksheets/sheet1.xml\"/><Relationship Id=\"rId2\" Type=\"{REL}/styles\" Target=\"styles.xml\"/>{more_rel}</Relationships>").into_bytes()),
        ("xl/styles.xml".into(), styles.into_bytes()), ("xl/worksheets/sheet1.xml".into(), sheet.into_bytes()),
    ];
    all.extend(files);
    zip(&all)
}
/// A zip archive without compression.
fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut dir) = (vec![], vec![]);
    for (name, text) in files {
        let crc = !text.iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }));
        let (at, n) = (out.len() as u32, text.len() as u32);
        // version, flags, method, time, date (01.01.1980)
        let mut common = vec![];
        for x in [20u16, 0x800, 0, 0, 0x21] { common.extend(x.to_le_bytes()) }
        for x in [crc, n, n] { common.extend(x.to_le_bytes()) }
        common.extend((name.len() as u16).to_le_bytes());
        common.extend([0, 0]);
        out.extend(b"PK\x03\x04"); out.extend(&common); out.extend(name.as_bytes()); out.extend(text);
        dir.extend(b"PK\x01\x02\x14\x00"); dir.extend(&common); dir.extend([0; 10]); dir.extend(at.to_le_bytes()); dir.extend(name.as_bytes());
    }
    let (at, n, k) = (out.len() as u32, dir.len() as u32, files.len() as u16);
    out.extend(dir);
    out.extend(b"PK\x05\x06\0\0\0\0"); out.extend(k.to_le_bytes()); out.extend(k.to_le_bytes()); out.extend(n.to_le_bytes()); out.extend(at.to_le_bytes()); out.extend([0, 0]);
    out
}
