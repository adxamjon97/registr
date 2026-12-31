//! `Диаграмма` as a drawing of a spreadsheet document: a template, a module that fills it, pages, HTML and charts of Excel in XLSX.
use andoza::bsl_text;
use registr::chart::Shape;
use registr::interp::Interp;
use registr::report::Report;
use registr::sheet::{sheet, Data, Sheet};
use registr::sheet_out::{save, save_sheet};
use registr::value::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Base { i: Interp, dir: PathBuf }
impl Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); } }
impl std::ops::Deref for Base { type Target = Interp; fn deref(&self) -> &Interp { &self.i } }
const NS: &str = "xmlns=\"http://v8.1c.ru/8.3/MDClasses\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\"";
const CODE: &str = bsl_text!(
    r#"
    |
    |Функция ИзМакета() Экспорт
    |  Рисунок = ПолучитьОбщийМакет("Сводка").Рисунки.Продажи;
    |  Д = Рисунок.Объект;
    |  Возврат "" + ТипЗнч(Д) + (Рисунок.ТипРисунка = ТипРисункаТабличногоДокумента.Диаграмма) + " " + Д.ТипДиаграммы + " " + Д.ОбластьЗаголовка.Текст + " " + Д.ОтображатьЗаголовок + Д.ОтображатьЛегенду + " " + Д.Серии[0].Текст + Д.Серии[0].Цвет.Красный + " " + Д.Точки[1].Текст + " " + Д.ПолучитьЗначение(1, 1).Значение + " " + Д.Серии.Количество() + Д.Точки.Количество();
    |КонецФункции
    |Функция Макет() Экспорт
    |  Возврат ПолучитьОбщийМакет("Сводка");
    |КонецФункции
    |Функция Заполненный(Вид = Неопределено) Экспорт
    |  Док = Новый ТабличныйДокумент;
    |  Область = ПолучитьОбщийМакет("Сводка").ПолучитьОбласть("Место");
    |  Д = Область.Рисунки.Продажи.Объект;
    |  Д.Очистить();
    |  Если Вид <> Неопределено Тогда Д.ТипДиаграммы = Вид; КонецЕсли;
    |  Д.ОбластьЗаголовка.Текст = "Итоги <1>";
    |  Приход = Д.Серии.Добавить("Приход");
    |  Приход.Цвет = Новый Цвет(1, 2, 3);
    |  Расход = Д.Серии.Добавить("Расход");
    |  Для Н = 1 По 3 Цикл
    |    Точка = Д.Точки.Добавить("Т" + Н);
    |    Точка.Расшифровка = "р" + Н;
    |    Д.УстановитьЗначение(Точка, Приход, Н * 10);
    |    Если Н <> 2 Тогда Д.УстановитьЗначение(Точка, Расход, Н + 0.5, , "сказано"); КонецЕсли;
    |  КонецЦикла;
    |  Док.Вывести(Область);
    |  Возврат Док;
    |КонецФункции
    |Функция Столбцы() Экспорт Возврат Заполненный(ТипДиаграммы.Гистограмма); КонецФункции
    |Функция Накопление() Экспорт Возврат Заполненный(ТипДиаграммы.ГистограммаСНакоплением); КонецФункции
    |Функция Доли() Экспорт Возврат Заполненный(ТипДиаграммы.ГистограммаНормированнаяГоризонтальная); КонецФункции
    |Функция Линии() Экспорт Возврат Заполненный(ТипДиаграммы.График); КонецФункции
    |Функция Области() Экспорт Возврат Заполненный(ТипДиаграммы.ГрафикСОбластямиИНакоплением); КонецФункции
    |Функция Круг() Экспорт Возврат Заполненный(ТипДиаграммы.Круговая); КонецФункции
    |Функция Своя() Экспорт
    |  Док = Новый ТабличныйДокумент;
    |  Т = Новый ТаблицаЗначений;
    |  Т.Колонки.Добавить("Товар");
    |  Т.Колонки.Добавить("Сумма");
    |  С = Т.Добавить(); С.Товар = "Кольцо"; С.Сумма = 5;
    |  Рисунок = Док.Рисунки.Добавить(ТипРисункаТабличногоДокумента.Диаграмма);
    |  Рисунок.Расположить(Док.Область(2, 1, 12, 5));
    |  Рисунок.Объект.ИсточникДанных = Т;
    |  План = Док.Рисунки.Добавить(ТипРисункаТабличногоДокумента.ДиаграммаГанта);
    |  План.Расположить(Док.Область(14, 1, 20, 5));
    |  План.Объект.ПолучитьЗначение(План.Объект.УстановитьТочку("Стены"), План.Объект.УстановитьСерию("Срок")).Добавить('20260302', '20260304');
    |  Возврат Док;
    |КонецФункции
    |Функция Копия() Экспорт
    |  Док = Заполненный();
    |  Копия = Док.ПолучитьОбласть("R1:R12");
    |  Копия.Рисунки[0].Объект.Точки.Очистить();
    |  Возврат "" + Копия.Рисунки[0].Объект.Точки.Количество() + Док.Рисунки[0].Объект.Точки.Количество();
    |КонецФункции
    |
    "#
);
fn base() -> Base {
    static NO: AtomicUsize = AtomicUsize::new(1);
    let d = std::env::temp_dir().join(format!("registr-chart-sheet-{}-{}", std::process::id(), NO.fetch_add(1, Ordering::SeqCst)));
    let put = |name: &str, text: &str| { let p = d.join(name); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, text).unwrap() };
    put("CommonModules/Код.xml", &format!("<MetaDataObject {NS}><CommonModule uuid=\"5b0c7f1a-3c52-4f0e-9d5e-000000000001\"><Properties><Name>Код</Name><Server>true</Server></Properties></CommonModule></MetaDataObject>"));
    put("CommonModules/Код/Ext/Module.bsl", CODE);
    put("CommonTemplates/Сводка.xml", &format!("<MetaDataObject {NS}><CommonTemplate uuid=\"5b0c7f1a-3c52-4f0e-9d5e-000000000002\"><Properties><Name>Сводка</Name><TemplateType>SpreadsheetDocument</TemplateType></Properties></CommonTemplate></MetaDataObject>"));
    let text = |tag: &str, t: &str| format!("<c:{tag}><v8:item><v8:lang>ru</v8:lang><v8:content>{t}</v8:content></v8:item></c:{tag}>");
    let end = |tag: &str, id: usize, color: &str, t: &str| format!("<c:{tag}><c:id>{id}</c:id><c:color>{color}</c:color>{}</c:{tag}>", text("text", t));
    let value = |p: usize, s: usize, v: &str| format!("<c:realDataItem><c:pointId>{p}</c:pointId><c:seriesId>{s}</c:seriesId><c:value>{v}</c:value></c:realDataItem>");
    let chart = [end("realSeriesData", 7, "#C81E0A", "Приход"), end("realSeriesData", 9, "auto", "Расход"), end("realExSeriesData", 1, "auto", "Сводная"), end("realPointData", 3, "auto", "Май"), end("realPointData", 4, "auto", "Июнь"), value(3, 7, "10"), value(4, 9, "2.5"), "<c:chartType>StackedColumn</c:chartType>".into(), text("title", "Продажи"), "<c:isShowTitle>true</c:isShowTitle><c:isShowLegend>false</c:isShowLegend><c:bkgColor>#FAF0E6</c:bkgColor><c:transparent>false</c:transparent>".into()].concat();
    put("CommonTemplates/Сводка/Ext/Template.xml", &format!("<document xmlns=\"http://v8.1c.ru/8.2/data/spreadsheet\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"><columns><size>6</size></columns>
<drawing><drawingType>Chart</drawingType><id>3</id><beginRow>1</beginRow><beginRowOffset>0</beginRowOffset><endRow>16</endRow><endRowOffset>0</endRowOffset><beginColumn>0</beginColumn><beginColumnOffset>0</beginColumnOffset><endColumn>6</endColumn><endColumnOffset>0</endColumnOffset><pictureSize>Stretch</pictureSize><object xmlns:c=\"http://v8.1c.ru/8.2/data/chart\" xsi:type=\"c:Chart\">{chart}</object></drawing>
<height>17</height><namedItem xsi:type=\"NamedItemCells\"><name>Место</name><area><type>Rows</type><beginRow>1</beginRow><endRow>16</endRow><beginColumn>-1</beginColumn><endColumn>-1</endColumn></area></namedItem><namedItem xsi:type=\"NamedItemDrawing\"><name>Продажи</name><drawingID>3</drawingID></namedItem></document>"));
    Base { i: Interp::open(&d, ":memory:").unwrap(), dir: d }
}
fn said(i: &Interp, name: &str) -> String { i.text(&i.call_export(&format!("Код.{name}"), vec![]).unwrap()).unwrap() }
fn paper(i: &Interp, name: &str) -> Data { let Value::Obj(o) = i.call_export(&format!("Код.{name}"), vec![]).unwrap() else { panic!("a document") }; let d = sheet(&o).unwrap().data.borrow().clone(); d }
fn words(s: &[Shape]) -> Vec<&str> { s.iter().filter_map(|s| if let Shape::Text { text, .. } = s { Some(text.as_str()) } else { None }).collect() }
fn fills(s: &[Shape]) -> Vec<[u8; 3]> { s.iter().filter_map(|s| if let Shape::Rect { fill, .. } = s { Some(*fill) } else { None }).collect() }
/// The file as text; `REGISTR_XLSX` names a folder to look at it with other programs.
fn excel(d: &Data, name: &str) -> String {
    let x = save(d, "XLSX").unwrap();
    if let Ok(dir) = std::env::var("REGISTR_XLSX") { std::fs::write(Path::new(&dir).join(format!("{name}.xlsx")), &x).unwrap() }
    String::from_utf8_lossy(&x).into_owned()
}
#[track_caller]
fn has(x: &str, all: &[&str]) { for t in all { assert!(x.contains(t), "no {t}\n{x}") } }

#[test]
fn a_template_gives_its_chart() {
    let i = base();
    assert_eq!(said(&i, "ИзМакета"), "ДиаграммаДа ГистограммаСНакоплением Продажи ДаНет Приход200 Июнь 2,5 22");
    let d = paper(&i, "Макет");
    let s = d.pictures[0].gantt.as_ref().unwrap().draw(500.0, 240.0);
    let (w, f) = (words(&s), fills(&s));
    // the legend is switched off, so the names of the series are nowhere
    assert!(w.contains(&"Продажи") && w.contains(&"Май") && !w.contains(&"Приход"), "{w:?}");
    assert!(f[0] == [0xFA, 0xF0, 0xE6] && f.contains(&[0xC8, 0x1E, 0x0A]), "{f:?}");
}
#[test]
fn a_module_fills_the_chart_and_a_copy_is_another_one() {
    let i = base();
    assert_eq!(said(&i, "Копия"), "03");
    // the template itself is as it was
    assert!(said(&i, "ИзМакета").ends_with("22"));
    let d = paper(&i, "Заполненный");
    let g = d.pictures[0].gantt.as_ref().unwrap();
    let find = |want: &str| (0..500).step_by(5).flat_map(|x| (0..240).step_by(5).map(move |y| (x as f32, y as f32))).map(|(x, y)| g.at(500.0, 240.0, x, y)).find(|h| h.tip == want);
    assert!(find("сказано").is_some_and(|h| h.details.is_some_and(|d| d.text() == "р1")));
    assert!(find("Т3, Приход: 30").is_some());
}
#[test]
fn the_chart_goes_to_pages_and_files() {
    let d = paper(&base(), "Заполненный");
    let h = String::from_utf8(save(&d, "HTML").unwrap()).unwrap();
    has(&h, &["<svg ", "Итоги &lt;1&gt;", "#010203"]);
    let s = Sheet::new(d);
    if let Ok(dir) = std::env::var("REGISTR_XLSX") { std::fs::write(Path::new(&dir).join("page.png"), save_sheet(&s, "PNG", "").unwrap()).unwrap() }
    assert!(save_sheet(&s, "PDF", "").unwrap().starts_with(b"%PDF") && save_sheet(&s, "PNG", "").unwrap().starts_with(b"\x89PNG"));
}
#[test]
fn each_kind_is_a_chart_of_excel() {
    let i = base();
    let x = excel(&paper(&i, "Столбцы"), "columns");
    has(&x, &["<c:barDir val=\"col\"/><c:grouping val=\"clustered\"/>", "<a:t>Итоги &lt;1&gt;</a:t>", "<a:srgbClr val=\"010203\"/>", "PartName=\"/xl/charts/chart1.xml\"", "Target=\"../charts/chart1.xml\"",
        "<sheet name=\"Данные диаграмм\" sheetId=\"2\" state=\"hidden\" r:id=\"rId3\"/>", "<c:f>'Данные диаграмм'!$B$2:$B$4</c:f>", "<c:f>'Данные диаграмм'!$A$2:$A$4</c:f>", "<c:pt idx=\"2\"><c:v>30</c:v></c:pt>", "<c r=\"C4\"><v>3.5</v></c>",
        "<xdr:from><xdr:col>0</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>0</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:from><xdr:to><xdr:col>6</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>15</xdr:row>"]);
    // a hole is no number, neither in the sheet nor in the chart
    assert!(x.contains("<c:ptCount val=\"3\"/><c:pt idx=\"0\"><c:v>1.5</c:v></c:pt><c:pt idx=\"2\"><c:v>3.5</c:v></c:pt></c:numCache>") && !x.contains("r=\"C3\""), "{x}");
    has(&excel(&paper(&i, "Накопление"), "stacked"), &["<c:grouping val=\"stacked\"/>", "<c:overlap val=\"100\"/>"]);
    has(&excel(&paper(&i, "Доли"), "share"), &["<c:barDir val=\"bar\"/><c:grouping val=\"percentStacked\"/>", "<c:orientation val=\"maxMin\"/>"]);
    has(&excel(&paper(&i, "Линии"), "lines"), &["<c:lineChart><c:grouping val=\"standard\"/>"]);
    has(&excel(&paper(&i, "Области"), "areas"), &["<c:areaChart><c:grouping val=\"stacked\"/>"]);
    // the parts of a circle are the series with their colours
    has(&excel(&paper(&i, "Круг"), "pie"), &["<c:pieChart>", "<c:dPt><c:idx val=\"0\"/><c:bubble3D val=\"0\"/><c:spPr><a:solidFill><a:srgbClr val=\"010203\"/>", "<c:v>60</c:v>"]);
}
#[test]
fn a_module_puts_charts_of_its_own() {
    let x = excel(&paper(&base(), "Своя"), "own");
    // the plan is not a chart of Excel and goes there as a picture
    has(&x, &["<c:v>Кольцо</c:v>", "Target=\"../charts/chart1.xml\"", "Target=\"../media/image2.png\"", "<c:v>Сумма</c:v>"]);
}
#[test]
fn a_report_with_a_chart_keeps_it_in_excel() {
    let i = Interp::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/forms"), ":memory:").unwrap();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    let r = Report::open(&i, i.cfg.objects.iter().position(|o| o.name == "АнализПродаж").unwrap()).unwrap().unwrap();
    let d = r.compose(&i, &r.setup(&i, "ПоМесяцам").unwrap()).unwrap_or_else(|x| panic!("{}", x.text)).data();
    let at = d.rows.iter().position(|r| r.chart.is_some()).unwrap();
    let x = excel(&d, "report");
    has(&x, &["Target=\"../charts/chart1.xml\"", "<xdr:oneCellAnchor>", &format!("<xdr:row>{at}</xdr:row>")]);
    // its row is hidden in the document, here it has the room
    assert!(!x.contains(&format!("<row r=\"{}\" hidden", at + 1)), "{x}");
}
#[test]
fn a_high_chart_moves_what_is_under_it() {
    use registr::chart::{Chart, Series};
    use registr::sheet::{Cell, Row};
    let c = Chart::new("ГистограммаГоризонтальная", "Много".into(), (0..60).map(|k| format!("т{k}")).collect(), vec![Series { name: "с".into(), values: vec![Some(5.into()); 60], sum: 0, own: String::new(), key: vec![] }]);
    let row = |t: &str| Row { cells: [(0, Cell { text: t.into(), ..Default::default() })].into(), ..Default::default() };
    let d = Data { rows: vec![row("верх"), Row { chart: Some(std::rc::Rc::new(c)), height: Some(0.0), ..Default::default() }, row("низ")], ..Default::default() };
    let x = excel(&d, "high");
    // a row of Excel is not higher than 409 points, so it takes two; the rest goes down
    has(&x, &["<c r=\"A1\" s=\"1\" t=\"inlineStr\"><is><t xml:space=\"preserve\">верх", "<row r=\"3\" ht=", "<c r=\"A4\" s=\"1\" t=\"inlineStr\"><is><t xml:space=\"preserve\">низ"]);
}
