//! `ДиаграммаГанта` on a spreadsheet document: a template, a module that fills it, pages and files.
use andoza::bsl_text;
use registr::chart::Shape;
use registr::interp::Interp;
use registr::sheet::{sheet, Data};
use registr::value::Value;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Base { i: Interp, dir: PathBuf }
impl Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); } }
impl std::ops::Deref for Base { type Target = Interp; fn deref(&self) -> &Interp { &self.i } }
const NS: &str = "xmlns=\"http://v8.1c.ru/8.3/MDClasses\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\"";
/// Works on a building: stages with works under them.
const WORKS: &str = bsl_text!(
    r#"
    |
    |Функция Заполненный() Экспорт
    |  Док = Новый ТабличныйДокумент;
    |  Макет = ПолучитьОбщийМакет("План");
    |  Область = Макет.ПолучитьОбласть("Работы");
    |  Рисунок = Область.Рисунки.Работы;
    |  Д = Рисунок.Объект;
    |  Д.Обновление = Ложь;
    |  Серия = Д.УстановитьСерию("Срок");
    |  Стены = Д.УстановитьТочку("Стены");
    |  Стены.Шрифт = Новый Шрифт("Arial", 10, Истина);
    |  Интервал = Д.ПолучитьЗначение(Стены, Серия).Добавить();
    |  Интервал.Начало = '20260302080000';
    |  Интервал.Конец = '20260304180000';
    |  Интервал.Цвет = Новый Цвет(200, 80, 40);
    |  Интервал.Текст = "Стены: три дня";
    |  Интервал.Расшифровка = "р1";
    |  Кладка = Д.УстановитьТочку("Кладка", "Стены");
    |  Д.ПолучитьЗначение(Кладка, Серия).Добавить('20260302080000', '20260303180000');
    |  Крыша = Д.УстановитьТочку("Крыша");
    |  Д.ПолучитьЗначение(Крыша, Серия).Добавить('20260304120000', '20260306180000');
    |  Д.ИнтервалыФона.Добавить('20260304000000', '20260305000000').Цвет = Новый Цвет(240, 230, 200);
    |  Шкала = Д.ОбластьПостроения.ШкалаВремени.Элементы;
    |  Шкала[0].Единица = ТипЕдиницыШкалыВремени.День;
    |  Шкала[0].ЛинииДелений = Новый Линия(ТипЛинииДиаграммы.Сплошная, 1);
    |  Шкала[0].ФорматДня = ФорматДняШкалыВремени.ДеньМесяца;
    |  Часы = Шкала.Добавить();
    |  Часы.Единица = ТипЕдиницыШкалыВремени.Час;
    |  Часы.ЛинииДелений = Новый Линия(ТипЛинииДиаграммы.Точечная, 1);
    |  Д.АвтоОпределениеПолногоИнтервала = Ложь;
    |  Д.ОтображениеИнтервала = ОтображениеИнтервалаДиаграммыГанта.Плоский;
    |  Д.ОбластьЛегенды.Расположение = РасположениеЛегендыДиаграммы.Нет;
    |  Д.РастягиваниеПоВертикали = РастягиваниеПоВертикалиДиаграммыГанта.РастягиватьСтрокиИДанные;
    |  Д.УстановитьПолныйИнтервал('20260302', '20260307');
    |  Рисунок.Высота = 60;
    |  Рисунок.Ширина = 180;
    |  Док.Вывести(Область);
    |  Возврат Док;
    |КонецФункции
    |Функция Части() Экспорт
    |  Д = Заполненный().Рисунки.Работы.Объект;
    |  Серия = Д.УстановитьСерию("Срок");
    |  О = "" + ТипЗнч(Д) + (ТипЗнч(Д) = Тип("ДиаграммаГанта")) + Д.Точки.Количество() + Д.Серии.Количество();
    |  Точка = Д.УстановитьТочку("Стены");
    |  Список = Новый Массив;
    |  Список.Добавить(Точка);
    |  О = О + " " + (Список.Найти(Д.Точки[0]) = 0) + (Д.УстановитьТочку("Кладка", Точка).Родитель = Точка);
    |  Для Каждого Интервал Из Д.ПолучитьЗначение(Точка, Серия) Цикл О = О + " " + Интервал.Текст + "/" + Интервал.Расшифровка + "/" + Формат(Интервал.Начало, "ДФ=dd.MM") + "/" + Интервал.Цвет.Красный; КонецЦикла;
    |  Точка.Значение = "Стены (3)";
    |  О = О + " " + Точка.Текст + " " + Д.ОбластьПостроения.ШкалаВремени.Элементы.Количество() + Д.ОбластьПостроения.ШкалаВремени.Элементы[1].Единица;
    |  Д.Точки.Удалить(Точка);
    |  Возврат О + " " + Д.Точки.Количество() + Д.Точки[0].Значение;
    |КонецФункции
    |Функция ИзМакета() Экспорт
    |  Д = ПолучитьОбщийМакет("План").Рисунки.Работы.Объект;
    |  Уровень = Д.ОбластьПостроения.ШкалаВремени.Элементы[0];
    |  Возврат "" + Д.Точки.Количество() + Уровень.Единица + Уровень.Кратность + Уровень.ФорматДня + Уровень.ЛинииДелений + Д.РастягиваниеПоВертикали + Д.ОтображениеИнтервала + Д.АвтоОпределениеПолногоИнтервала + Д.ОбластьЗаголовка.Текст + Формат(Д.НачалоПолногоИнтервала, "ДФ=yyyy-MM-dd");
    |КонецФункции
    |Функция Область() Экспорт
    |  Возврат ПолучитьОбщийМакет("План").ПолучитьОбласть("Работы");
    |КонецФункции
    |Функция Дни() Экспорт
    |  Возврат Формат(Дата("02.03.2026 4:05:00 "), "ДФ='yyyy-MM-dd HH:mm:ss'") + "/" + Формат(Дата("02.03.2026"), "ДФ='yyyy-MM-dd HH:mm:ss'");
    |КонецФункции
    |Функция Свернутый() Экспорт
    |  Док = Заполненный();
    |  Д = Док.Рисунки[0].Объект;
    |  Д.СвернутьТочку(Д.Точки[0], Истина);
    |  Возврат Док;
    |КонецФункции
    |Функция Длинный() Экспорт
    |  Док = Заполненный();
    |  Док.Рисунки.Работы.Высота = 500;
    |  Возврат Док;
    |КонецФункции
    |Функция Рисунки() Экспорт
    |  Док = Заполненный();
    |  Рисунок = Док.Области.Работы;
    |  О = "" + Док.Рисунки.Количество() + Рисунок.Имя + (Рисунок.ТипРисунка = ТипРисункаТабличногоДокумента.ДиаграммаГанта) + Рисунок.Высота + "/" + Рисунок.Ширина;
    |  Рисунок.Верх = 30;
    |  О = О + " " + Рисунок.Верх + "/" + Рисунок.Высота;
    |  Док.Рисунки.Удалить(Рисунок);
    |  Возврат О + " " + Док.Рисунки.Количество();
    |КонецФункции
    |
    "#
);
fn base() -> Base {
    static NO: AtomicUsize = AtomicUsize::new(1);
    let d = std::env::temp_dir().join(format!("registr-gantt-{}-{}", std::process::id(), NO.fetch_add(1, Ordering::SeqCst)));
    let put = |name: &str, text: &str| { let p = d.join(name); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, text).unwrap() };
    put("CommonModules/Код.xml", &format!("<MetaDataObject {NS}><CommonModule uuid=\"5b0c7f1a-3c52-4f0e-9d5e-000000000001\"><Properties><Name>Код</Name><Server>true</Server></Properties></CommonModule></MetaDataObject>"));
    put("CommonModules/Код/Ext/Module.bsl", WORKS);
    put("CommonTemplates/План.xml", &format!("<MetaDataObject {NS}><CommonTemplate uuid=\"5b0c7f1a-3c52-4f0e-9d5e-000000000002\"><Properties><Name>План</Name><TemplateType>SpreadsheetDocument</TemplateType></Properties></CommonTemplate></MetaDataObject>"));
    put("CommonTemplates/План/Ext/Template.xml", "<document xmlns=\"http://v8.1c.ru/8.2/data/spreadsheet\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:v8ui=\"http://v8.1c.ru/8.1/data/ui\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"><columns><size>4</size></columns><rowsItem><index>0</index><row><empty>true</empty></row></rowsItem>
<drawing><drawingType>GanttChart</drawingType><id>3</id><beginRow>1</beginRow><beginRowOffset>0</beginRowOffset><endRow>6</endRow><endRowOffset>0</endRowOffset><beginColumn>0</beginColumn><beginColumnOffset>0</beginColumnOffset><endColumn>4</endColumn><endColumnOffset>0</endColumnOffset><pictureSize>Stretch</pictureSize>
<object xmlns:c=\"http://v8.1c.ru/8.2/data/chart\" xsi:type=\"c:GanttChart\"><c:chart><c:title><v8:item><v8:lang>ru</v8:lang><v8:content>Ход работ</v8:content></v8:item></c:title><c:isShowTitle>true</c:isShowTitle><c:isShowLegend>true</c:isShowLegend></c:chart>
<c:points><c:value><c:key>0</c:key><c:parentKey>0</c:parentKey><c:title/></c:value></c:points><c:series><c:value><c:key>0</c:key><c:title/></c:value></c:series>
<c:timeScale><c:placement>Top</c:placement><c:level><c:measure>Week</c:measure><c:interval>2</c:interval><c:show>true</c:show><c:line width=\"1\" gap=\"false\"><v8ui:style xsi:type=\"v8ui:ChartLineType\">Dashed</v8ui:style></c:line><c:dayFormatRule>WeekDay</c:dayFormatRule></c:level></c:timeScale>
<c:autoFullInterval>true</c:autoFullInterval><c:fullIntervalBegin>2026-03-01T00:00:00</c:fullIntervalBegin><c:fullIntervalEnd>2026-03-31T23:59:59</c:fullIntervalEnd><c:intervalDrawType>Gradient</c:intervalDrawType><c:verticalStretch>StretchRows</c:verticalStretch></object></drawing>
<height>7</height><namedItem xsi:type=\"NamedItemCells\"><name>Работы</name><area><type>Rows</type><beginRow>1</beginRow><endRow>6</endRow><beginColumn>-1</beginColumn><endColumn>-1</endColumn></area></namedItem><namedItem xsi:type=\"NamedItemDrawing\"><name>Работы</name><drawingID>3</drawingID></namedItem></document>");
    Base { i: Interp::open(&d, ":memory:").unwrap(), dir: d }
}
fn said(i: &Interp, name: &str) -> String { i.text(&i.call_export(&format!("Код.{name}"), vec![]).unwrap()).unwrap() }
fn paper(i: &Interp, name: &str) -> Data { let Value::Obj(o) = i.call_export(&format!("Код.{name}"), vec![]).unwrap() else { panic!("a document") }; let d = sheet(&o).unwrap().data.borrow().clone(); d }
fn words(s: &[Shape]) -> Vec<&str> { s.iter().filter_map(|s| if let Shape::Text { text, .. } = s { Some(text.as_str()) } else { None }).collect() }
fn bars(s: &[Shape]) -> Vec<(f32, f32, [u8; 3])> { s.iter().filter_map(|s| if let Shape::Rect { x, w, fill, tip, .. } = s { (!tip.is_empty()).then_some((x.round(), w.round(), *fill)) } else { None }).collect() }

#[test]
fn a_template_gives_its_chart() {
    assert_eq!(said(&base(), "ИзМакета"), "0Неделя2ДеньНеделиПунктир 1РастягиватьСтрокиГрадиентныйДаХод работ2026-03-01");
}
#[test]
fn a_module_fills_the_chart() {
    let i = base();
    assert_eq!(said(&i, "Части"), "ДиаграммаГантаДа21 ДаДа Стены: три дня/р1/02.03/200 Стены (3) 2Час 1Крыша");
    // the template itself is as it was
    assert!(said(&i, "ИзМакета").starts_with('0'));
}
#[test]
fn an_area_keeps_its_names() {
    let i = base();
    let Value::Obj(o) = i.call_export("Код.Область", vec![]).unwrap() else { panic!() };
    assert_eq!(sheet(&o).unwrap().data.borrow().names, [("Работы".to_string(), registr::sheet::Area { rows: Some((0, 5)), cols: None })]);
}
#[test]
fn a_date_is_read_from_words() { assert_eq!(said(&base(), "Дни"), "2026-03-02 04:05:00/2026-03-02 00:00:00"); }
#[test]
fn a_drawing_has_a_place_on_the_document() {
    assert_eq!(said(&base(), "Рисунки"), "1РаботыДа60/180 30/60 0");
}
#[test]
fn the_chart_is_drawn_to_scale() {
    let d = paper(&base(), "Заполненный");
    let g = d.pictures[0].gantt.as_ref().unwrap();
    let s = g.draw(1000.0, 200.0);
    let w = words(&s);
    assert!(["Ход работ", "2 мар", "6 мар", "12:00", "Стены", "Кладка", "Крыша"].iter().all(|t| w.contains(t)), "{w:?}");
    let b = bars(&s);
    // five days across: 58 hours of 120, 34 of 120
    assert_eq!((b.len(), b[0].2), (3, [200, 80, 40]));
    assert!((b[0].1 / b[1].1 - 58.0 / 34.0).abs() < 0.02, "{b:?}");
    let hit = g.at(1000.0, 200.0, b[0].0 + 5.0, 80.0);
    assert_eq!((hit.tip.as_str(), matches!(&hit.details, Some(Value::Str(t)) if &**t == "р1")), ("Стены: три дня", true));
    // a chart that has no room says so
    assert!(words(&g.draw(1000.0, 95.0)).contains(&"Ещё строк: 2"));
}
#[test]
fn a_folded_point_hides_what_is_under_it() {
    let d = paper(&base(), "Свернутый");
    let g = d.pictures[0].gantt.as_ref().unwrap();
    assert_eq!(bars(&g.draw(1000.0, 200.0)).len(), 2);
    let id = (0..200).find_map(|y| g.at(1000.0, 200.0, 10.0, y as f32).fold).unwrap();
    g.fold(id);
    assert_eq!(bars(&g.draw(1000.0, 200.0)).len(), 3);
}
#[test]
fn the_chart_goes_to_files_and_threads() {
    let i = base();
    let d = paper(&i, "Заполненный");
    let page = registr::sheet_out::html(&d, "");
    assert!(page.contains("<svg") && page.contains("Стены: три дня") && page.contains(">Крыша</text>"));
    assert!(registr::sheet_out::save(&d, "PDF").unwrap().len() > 2000);
    // a picture has the whole chart, 60 millimetres of it
    let png = registr::picture::Image::new(registr::sheet_out::save(&d, "PNG").unwrap()).unwrap();
    assert!(png.height as f32 >= 60.0 * 96.0 / 25.4, "{}", png.height);
    let other = registr::report::Page::of(d.clone(), 0);
    let back = std::thread::spawn(move || { let d = other.data(); words(&d.pictures[0].gantt.as_ref().unwrap().draw(1000.0, 200.0)).len() }).join().unwrap();
    assert_eq!(back, words(&d.pictures[0].gantt.as_ref().unwrap().draw(1000.0, 200.0)).len());
}
#[test]
fn a_tall_chart_goes_on_at_the_next_page() {
    let i = base();
    let Value::Obj(o) = i.call_export("Код.Длинный", vec![]).unwrap() else { panic!() };
    let p = registr::pages::Paged::of(sheet(&o).unwrap(), false);
    let parts: Vec<(f32, f32)> = p.pages.iter().map(|(d, l)| { let q = l.frame(&d.pictures[0]); (q[1].round(), (q[3] - q[1]).round()) }).collect();
    assert_eq!(parts.len(), 2);
    assert!(parts[0].1 == parts[1].1 && parts[1].0 < -900.0, "{parts:?}");
}
