//! Charts of a spreadsheet document in an XLSX file: each is a chart of Excel (DrawingML, ECMA-376 part 1, 21.2) over numbers of a hidden sheet, so a person may go on working with it there.
use crate::chart::{Chart, Form};
use crate::sheet_out::{clean, hex, place};
use crate::sheet::Data;
use rust_decimal::Decimal;
use std::borrow::Cow;
use std::fmt::Write;

/// The highest row of Excel is 409 points; a chart that needs more takes several rows of so many pixels.
const ROW: f32 = 540.0;
/// The document with real rows under the charts of a report: there they stand in a hidden row, and a window finds the room itself. With each chart: its row, width and height in pixels. Without such charts nothing is copied.
pub(crate) fn roomy(d: &Data) -> (Cow<'_, Data>, Vec<(usize, f32, f32)>) {
    if d.rows.iter().all(|r| r.chart.is_none()) { return (Cow::Borrowed(d), vec![]) }

    let lay = crate::pages::Lay::with_charts(d, &Default::default());
    let mut out = Data { rows: vec![], ..d.clone() };
    let (mut at, mut places) = (vec![], vec![]);
    for (r, row) in d.rows.iter().enumerate() {
        at.push(out.rows.len());
        let Some(q) = lay.plot(r) else { out.rows.push(row.clone()); continue };
        places.push((out.rows.len(), q[2] - q[0], q[3] - q[1]));
        let high = lay.high(r);
        let n = (high / ROW).ceil().max(1.0);
        out.rows.push(crate::sheet::Row { height: Some(high / n * 3.0), ..row.clone() });
        for _ in 1..n as usize { out.rows.push(crate::sheet::Row { cols: row.cols.clone(), height: Some(high / n * 3.0), level: row.level, ..Default::default() }) }
    }
    let to = |r: usize| at.get(r).copied().unwrap_or(r + out.rows.len() - d.rows.len());
    for p in &mut out.pictures { p.rows = (to(p.rows.0), to(p.rows.1)) }
    (Cow::Owned(out), places)
}

/// Charts on their way into a file: their parts and the rows of the sheet with the numbers.
#[derive(Default)]
pub(crate) struct Charts { pub parts: Vec<String>, rows: String, count: usize }
impl Charts {
    pub const SHEET: &'static str = "Данные диаграмм";
    /// The sheet with the numbers.
    pub fn data(&self) -> &str { &self.rows }
    /// Puts a row of the hidden sheet, gives its number from 0.
    fn row(&mut self, name: &str, cells: impl Iterator<Item = String>) -> usize {
        let r = self.count;
        let _ = write!(self.rows, "<row r=\"{}\"><c r=\"{}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>{}</row>", r + 1, place(r, 0), clean(name), cells.collect::<String>());
        self.count += 1;
        r
    }
    /// Takes a chart as it is seen now. `back`: the colour behind it.
    pub fn add(&mut self, c: &Chart, back: Option<[u8; 3]>) {
        let s = c.show(c.view.as_ref());
        let ink = c.ink(&s);
        let seen: Vec<_> = s.entries.iter().filter(|e| !e.off).collect();
        let pie = s.form == Form::Pie;
        // a circle is one series, its parts are the points
        let value = |p: usize, k: usize| -> Option<Decimal> { if pie { seen[p].values.first() } else { seen[k].values.get(p) }.copied().flatten() };
        let points: Vec<&str> = if pie { seen.iter().map(|e| e.name.as_str()).collect() } else { s.points.iter().map(|p| p.name.as_str()).collect() };
        let title = c.heading().unwrap_or(c.caption());
        let names: Vec<&str> = if points.is_empty() { vec![] } else if pie { vec![title] } else { seen.iter().map(|e| e.name.as_str()).collect() };
        let whole = (0..points.len()).all(|p| (0..names.len()).all(|k| value(p, k).is_none_or(|v| v.fract().is_zero())));
        let format = if whole { "#,##0" } else { "#,##0.00" };

        let head = self.count;
        self.row("", names.iter().enumerate().map(|(k, n)| format!("<c r=\"{}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", place(head, k + 1), clean(n))));
        for (p, name) in points.iter().enumerate() { let r = self.count; self.row(name, (0..names.len()).filter_map(|k| Some(format!("<c r=\"{}\"><v>{}</v></c>", place(r, k + 1), value(p, k)?)))); }
        self.row("", std::iter::empty());

        let cell = |r: usize, c: usize| { let t = place(r, c); let n = t.find(|x: char| x.is_ascii_digit()).unwrap_or(0); format!("${}${}", &t[..n], &t[n..]) };
        let range = |c: usize| format!("'{}'!{}:{}", Self::SHEET, cell(head + 1, c), cell(head + points.len(), c));
        let fill = |c: [u8; 3]| format!("<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>", hex(c));
        let texts: String = points.iter().enumerate().map(|(p, t)| format!("<c:pt idx=\"{p}\"><c:v>{}</c:v></c:pt>", clean(t))).collect();
        let mut series = String::new();
        for (k, name) in names.iter().enumerate() {
            let color = ink.series[seen[k].color.min(ink.series.len() - 1)];
            let look = match s.form {
                Form::Line => format!("<c:spPr><a:ln w=\"28575\" cap=\"rnd\">{}<a:round/></a:ln></c:spPr><c:marker><c:symbol val=\"circle\"/><c:size val=\"5\"/><c:spPr>{}</c:spPr></c:marker>", fill(color), fill(color)),
                Form::Column | Form::Bar => format!("<c:spPr>{}</c:spPr><c:invertIfNegative val=\"0\"/>", fill(color)),
                // those behind are seen through
                Form::Area => format!("<c:spPr><a:solidFill><a:srgbClr val=\"{}\"><a:alpha val=\"{}\"/></a:srgbClr></a:solidFill></c:spPr>", hex(color), if s.stacked { 90_000 } else { 45_000 }),
                Form::Pie => seen.iter().enumerate().map(|(p, e)| format!("<c:dPt><c:idx val=\"{p}\"/><c:bubble3D val=\"0\"/><c:spPr>{}</c:spPr></c:dPt>", fill(ink.series[e.color.min(ink.series.len() - 1)]))).collect(),
            };
            let labels = if pie { "<c:dLbls><c:numFmt formatCode=\"0.0%\" sourceLinked=\"0\"/><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr><c:dLblPos val=\"outEnd\"/><c:showLegendKey val=\"0\"/><c:showVal val=\"0\"/><c:showCatName val=\"0\"/><c:showSerName val=\"0\"/><c:showPercent val=\"1\"/><c:showBubbleSize val=\"0\"/></c:dLbls>" } else { "" };
            let numbers: String = (0..points.len()).filter_map(|p| Some(format!("<c:pt idx=\"{p}\"><c:v>{}</c:v></c:pt>", value(p, k)?))).collect();
            let _ = write!(series, "<c:ser><c:idx val=\"{k}\"/><c:order val=\"{k}\"/><c:tx><c:strRef><c:f>'{}'!{}</c:f><c:strCache><c:ptCount val=\"1\"/><c:pt idx=\"0\"><c:v>{}</c:v></c:pt></c:strCache></c:strRef></c:tx>{look}{labels}<c:cat><c:strRef><c:f>{}</c:f><c:strCache><c:ptCount val=\"{n}\"/>{texts}</c:strCache></c:strRef></c:cat><c:val><c:numRef><c:f>{}</c:f><c:numCache><c:formatCode>{format}</c:formatCode><c:ptCount val=\"{n}\"/>{numbers}</c:numCache></c:numRef></c:val>{}</c:ser>",
                Self::SHEET, cell(head, k + 1), clean(name), range(0), range(k + 1), if s.form == Form::Line { "<c:smooth val=\"0\"/>" } else { "" }, n = points.len());
        }

        let grouping = if s.share { "percentStacked" } else if s.stacked { "stacked" } else if matches!(s.form, Form::Column | Form::Bar) { "clustered" } else { "standard" };
        const AXES: &str = "<c:axId val=\"111111111\"/><c:axId val=\"222222222\"/>";
        let lying = s.form == Form::Bar;
        let plot = match s.form {
            Form::Column | Form::Bar => format!("<c:barChart><c:barDir val=\"{}\"/><c:grouping val=\"{grouping}\"/><c:varyColors val=\"0\"/>{series}<c:gapWidth val=\"60\"/>{}{AXES}</c:barChart>", if lying { "bar" } else { "col" }, if s.stacked { "<c:overlap val=\"100\"/>" } else { "" }),
            Form::Line => format!("<c:lineChart><c:grouping val=\"{grouping}\"/><c:varyColors val=\"0\"/>{series}<c:marker val=\"1\"/>{AXES}</c:lineChart>"),
            Form::Area => format!("<c:areaChart><c:grouping val=\"{grouping}\"/><c:varyColors val=\"0\"/>{series}{AXES}</c:areaChart>"),
            Form::Pie => format!("<c:pieChart><c:varyColors val=\"1\"/>{series}<c:firstSliceAng val=\"0\"/></c:pieChart>"),
        };
        let line = |c: [u8; 3]| format!("<c:spPr><a:ln w=\"9525\">{}</a:ln></c:spPr>", fill(c));
        // the first point of lying bars is at the top, and the numbers stay under them
        let axes = if pie { String::new() } else { format!(
            "<c:catAx><c:axId val=\"111111111\"/><c:scaling><c:orientation val=\"{}\"/></c:scaling><c:delete val=\"0\"/><c:axPos val=\"{}\"/><c:numFmt formatCode=\"General\" sourceLinked=\"0\"/><c:majorTickMark val=\"none\"/><c:minorTickMark val=\"none\"/><c:tickLblPos val=\"low\"/>{}<c:crossAx val=\"222222222\"/><c:crosses val=\"autoZero\"/><c:auto val=\"0\"/><c:lblAlgn val=\"ctr\"/><c:lblOffset val=\"100\"/><c:noMultiLvlLbl val=\"1\"/></c:catAx><c:valAx><c:axId val=\"222222222\"/><c:scaling><c:orientation val=\"minMax\"/></c:scaling><c:delete val=\"0\"/><c:axPos val=\"{}\"/><c:majorGridlines>{}</c:majorGridlines><c:numFmt formatCode=\"{}\" sourceLinked=\"0\"/><c:majorTickMark val=\"none\"/><c:minorTickMark val=\"none\"/><c:tickLblPos val=\"nextTo\"/>{}<c:crossAx val=\"111111111\"/><c:crosses val=\"{}\"/><c:crossBetween val=\"between\"/></c:valAx>",
            if lying { "maxMin" } else { "minMax" }, if lying { "l" } else { "b" }, line(ink.axis), if lying { "b" } else { "l" }, line(ink.grid), if s.share { "0%" } else { format }, line(ink.axis), if lying { "max" } else { "autoZero" }) };
        let title = if title.is_empty() || names.is_empty() { "<c:autoTitleDeleted val=\"1\"/>".into() } else { format!("<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:pPr><a:defRPr sz=\"1000\" b=\"1\"/></a:pPr><a:r><a:rPr lang=\"ru-RU\" sz=\"1000\" b=\"1\"/><a:t>{}</a:t></a:r></a:p></c:rich></c:tx><c:overlay val=\"0\"/></c:title><c:autoTitleDeleted val=\"0\"/>", clean(title)) };
        let legend = if c.legend && (s.many || pie) { "<c:legend><c:legendPos val=\"t\"/><c:overlay val=\"0\"/></c:legend>" } else { "" };
        // the numbers are on a hidden sheet and have to be drawn all the same
        self.parts.push(format!("<c:chartSpace xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><c:roundedCorners val=\"0\"/><c:chart>{title}<c:plotArea><c:layout/>{plot}{axes}</c:plotArea>{legend}<c:plotVisOnly val=\"0\"/><c:dispBlanksAs val=\"gap\"/></c:chart><c:spPr>{}<a:ln><a:noFill/></a:ln></c:spPr><c:txPr><a:bodyPr/><a:p><a:pPr><a:defRPr sz=\"900\"/></a:pPr><a:endParaRPr lang=\"ru-RU\"/></a:p></c:txPr></c:chartSpace>", fill(back.unwrap_or(ink.paper))));
    }
}
