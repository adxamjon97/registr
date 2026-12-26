//! Forms of a configuration without a window: the module, events, tables, lists, questions.
use registr::form::{Ask, form};
use registr::interp::Interp;
use registr::objects::Obj;
use registr::value::Value;
use std::path::Path;
use std::rc::Rc;

fn base() -> Interp {
    let i = Interp::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/forms"), ":memory:").unwrap();
    i.call_export("Начало.Заполнить", vec![]).unwrap();
    i
}
fn meta(i: &Interp, name: &str) -> usize { i.cfg.objects.iter().position(|o| o.name == name).unwrap() }
fn item(f: &Rc<Obj>, name: &str) -> usize { form(f).items.borrow().iter().position(|i| i.name == name).unwrap_or_else(|| panic!("no element {name}")) }
fn opened(i: &Interp) -> Rc<Obj> { i.asks.borrow_mut().drain(..).find_map(|a| if let Ask::Open(f) = a { Some(f) } else { None }).expect("a form opens") }
fn text(i: &Interp, f: &Rc<Obj>, name: &str, row: Option<usize>) -> String { i.show_text(f, item(f, name), row).replace('\u{a0}', "") }
fn num(n: &str) -> Value { Value::Num(n.parse().unwrap()) }
fn find(i: &Interp, table: &str, name: &str) -> Value { i.query(&format!("ВЫБРАТЬ Т.Ссылка ИЗ Справочник.{table} КАК Т ГДЕ Т.Наименование = \"{name}\""), &Rc::new(Obj::Struct(Default::default()))).unwrap().last().unwrap().rows[0][0].clone() }

#[test]
fn a_new_order_is_filled_counted_and_posted() {
    let i = base();
    assert!(i.object_form(meta(&i, "Заказ"), None).unwrap());
    let f = opened(&i);
    // ПриСозданииНаСервере and ПриОткрытии have run
    assert_eq!(text(&i, &f, "Комментарий", None), "Новый заказ");
    let why = item(&f, "ПричинаСрочности");
    assert!(!form(&f).items.borrow()[why].visible);
    i.enter(&f, item(&f, "Срочный"), None, Value::Bool(true)).unwrap();
    assert!(form(&f).items.borrow()[why].visible);

    let t = item(&f, "Товары");
    assert!(i.add_row(&f, t, false).unwrap());
    i.enter(&f, item(&f, "ТоварыТовар"), Some(0), find(&i, "Товары", "Цепь")).unwrap();
    assert_eq!(text(&i, &f, "ТоварыСумма", Some(0)), "2400,50");
    i.enter(&f, item(&f, "ТоварыКоличество"), Some(0), num("3")).unwrap();
    assert_eq!(text(&i, &f, "ИтогСтрокой", None), "7201,50");
    assert!(!i.editable(&f, item(&f, "ТоварыСумма")));

    // the question waits for its answer
    i.press(&f, item(&f, "Скидка")).unwrap();
    let Some(Ask::Question { buttons, notify, .. }) = i.asks.borrow_mut().pop() else { panic!("a question") };
    i.notify(&notify, buttons[0].0.clone()).unwrap();
    assert_eq!(text(&i, &f, "ИтогСтрокой", None), "6481,35");

    // the client is required: it is not posted, the form stays
    let post = i.standard(&f)[0].0;
    let _ = i.command(&f, &format!("Form.StandardCommand.{post}"));
    assert!(form(&f).open.get() && form(&f).dirty.get());
    i.enter(&f, item(&f, "Клиент"), None, find(&i, "Клиенты", "ИП Каримов")).unwrap();
    i.command(&f, &format!("Form.StandardCommand.{post}")).unwrap();
    assert!(!form(&f).open.get());
    let r = i.query("ВЫБРАТЬ З.СуммаДокумента, З.Проведен ИЗ Документ.Заказ КАК З ГДЕ З.Комментарий = \"Новый заказ\"", &Rc::new(Obj::Struct(Default::default()))).unwrap();
    assert!(matches!(&r[0].rows[0][..], [Value::Num(n), Value::Bool(true)] if n.to_string() == "6481.35"), "{:?}", r[0].rows.len());
}
#[test]
fn a_dirty_form_asks_before_it_closes() {
    let i = base();
    i.object_form(meta(&i, "Заказ"), None).unwrap();
    let f = opened(&i);
    i.enter(&f, item(&f, "Срочный"), None, Value::Bool(true)).unwrap();
    i.command(&f, "Form.StandardCommand.Close").unwrap();
    assert!(form(&f).open.get());
    assert!(matches!(i.asks.borrow_mut().pop(), Some(Ask::Close(x)) if Rc::ptr_eq(&x, &f)));
    assert!(i.close_form(&f, Value::Undefined, true).unwrap());
    assert!(!form(&f).open.get());
}
#[test]
fn a_list_filters_and_opens_the_row() {
    let i = base();
    let f = i.open_named("Документ.Заказ.ФормаСписка", &Value::Undefined).unwrap().unwrap();
    assert!(i.show_form(&f).unwrap());
    i.asks.borrow_mut().clear();
    let t = item(&f, "Список");
    assert!(i.is_list(&f, t));
    assert_eq!(i.count_rows(&f, t).unwrap(), 3);
    assert_eq!([0, 1, 2].map(|r| text(&i, &f, "СписокНомер", Some(r))), ["000003", "000002", "000001"]);
    i.enter(&f, item(&f, "ТолькоСрочные"), None, Value::Bool(true)).unwrap();
    assert_eq!(i.count_rows(&f, t).unwrap(), 1);
    assert_eq!((text(&i, &f, "СписокКлиент", Some(0)), text(&i, &f, "СписокСуммаДокумента", Some(0))), ("ИП Каримов".into(), "3000,00".into()));
    i.stand(&f, t, Some(0)).unwrap();
    i.choose_row(&f, t, None).unwrap();
    let o = opened(&i);
    assert_eq!(text(&i, &o, "ТоварыКоличество", Some(0)), "2,00");
    assert!(!form(&o).dirty.get());
    // what is changed in the document is seen in the list
    i.enter(&o, item(&o, "Срочный"), None, Value::Bool(false)).unwrap();
    assert!(i.write_form(&o, None).unwrap());
    assert_eq!(i.count_rows(&f, t).unwrap(), 0);
}
fn run(i: &Interp, name: &str) -> Rc<Obj> { match i.call_export(name, vec![]).unwrap() { Value::Obj(o) => o, _ => panic!("an object") } }
fn cells(o: &Rc<Obj>) -> Vec<Vec<String>> {
    let d = registr::sheet::sheet(o).unwrap().data.borrow().clone();
    d.rows.iter().map(|r| r.cells.values().map(|c| c.text.replace('\u{a0}', "")).collect()).collect()
}
#[test]
fn a_report_is_put_together_from_a_template() {
    let i = base();
    let f = i.open_named("Отчет.Продажи.Форма.Форма", &Value::Undefined).unwrap().unwrap();
    let Value::Obj(s) = i.path_value(&f, "результат").unwrap() else { panic!() };
    assert_eq!(cells(&s), [vec!["Продажи по клиентам"], vec!["Клиент, товар", "Количество", "Сумма"], vec!["ИП Каримов", "2,00", "3000,00"], vec!["Кольцо", "2,00", "3000,00"], vec!["ООО «Восток»", "4,00", "6000,00"], vec!["Кольцо", "1,00", "1500,00"], vec!["Кольцо", "3,00", "4500,00"], vec!["Всего заказов: 3"]]);
    {
        let s = registr::sheet::sheet(&s).unwrap();
        let d = s.data.borrow();
        assert_eq!(d.size(), (8, 4));
        assert_eq!((d.rows[3].cols[1], d.rows[3].cols[3], d.rows[0].height, d.rows[0].cells[&1].span), (240.0, 96.0, Some(84.0), (2, 0)));
        let look = &d.rows[0].cells[&1].style;
        assert!(look.font.as_ref().is_some_and(|f| f.bold && f.size == 14.0), "the font of an element of style");
        assert_eq!((d.rows[1].cells[&2].style.back, d.rows[1].cells[&2].style.border), (Some([0xDF, 0xF1, 0xEC]), [Some(1); 4]));
        assert!(matches!(d.rows[3].cells[&1].details, Some(Value::Ref(..))));
        assert_eq!(d.owner(0, 3), (0, 1));
        // the picture of the template came with its header, hanging on the fourth column
        let p = &d.pictures[0];
        assert_eq!((d.pictures.len(), p.name.as_str(), p.rows, p.cols, p.offset[0], p.fit), (1, "Логотип", (0, 1), (3, 4), 2.0, registr::picture::Fit::Keep));
        assert_eq!(p.image.as_ref().map(|i| (i.width, i.height)), Some((4, 4)));
        let h = registr::sheet_out::html(&d, "Продажи");
        assert!(h.contains("colspan=\"3\"") && h.contains("ООО «Восток»"));
        assert!(h.contains("<img alt=\"Логотип\" src=\"data:image/png;base64,iVBORw0KGgoAAAAN"), "{h}");
        assert!(registr::sheet_out::save(&d, "XLSX").unwrap().starts_with(b"PK"));
        assert!(registr::sheet_out::save(&d, "PDF").unwrap().starts_with(b"%PDF-1.7"));
        assert!(registr::sheet_out::save(&d, "MXL").is_err());
    }
    // a double click: the module takes a client, a document opens by itself
    let k = item(&f, "Результат");
    i.open_detail(&f, k, 2, 1).unwrap();
    assert!(matches!(i.asks.borrow_mut().pop(), Some(Ask::Warning { text, .. }) if text == "Клиент: ИП Каримов"));
    i.open_detail(&f, k, 3, 1).unwrap();
    assert!(matches!(i.asks.borrow_mut().pop(), Some(Ask::Open(_))));
    i.enter(&f, item(&f, "ТолькоСрочные"), None, Value::Bool(true)).unwrap();
    assert_eq!(cells(&s).last().unwrap(), &["Всего заказов: 1"]);
}
#[test]
fn a_sheet_is_changed_by_a_module() {
    let i = base();
    let s = run(&i, "Начало.СобратьТаблицу");
    let d = registr::sheet::sheet(&s).unwrap().data.borrow().clone();
    assert_eq!(cells(&s), [vec!["Итого", "10"], vec![], vec!["*"]]);
    let c = &d.rows[0].cells[&0];
    assert_eq!((c.style.back, c.style.fore, c.span, d.col(0, 0)), (Some([255, 255, 0]), Some([1, 2, 3]), (0, 1), 160.0));
    assert!(c.style.font.as_ref().is_some_and(|f| f.bold && f.size == 12.0));
    assert_eq!(d.rows[0].cells[&1].style.border, [Some(2); 4]);
    let p = std::env::temp_dir().join(format!("registr-sheet-{}.pdf", std::process::id()));
    for (kind, start) in [("PDF", &b"%PDF-1.7"[..]), ("PNG", b"\x89PNG")] {
        i.call_method(&Value::Obj(s.clone()), "Записать", vec![Value::str(&p.to_string_lossy()), Value::Sys("ТипФайлаТабличногоДокумента".into(), kind.into())]).unwrap();
        assert!(std::fs::read(&p).unwrap().starts_with(start));
    }
    std::fs::remove_file(p).unwrap();
}
#[test]
fn pictures_groups_and_column_breaks_of_a_sheet() {
    let i = base();
    // a PNG for the module to take from a file
    let png = std::env::temp_dir().join(format!("registr-picture-{}.png", std::process::id()));
    std::fs::write(&png, logo()).unwrap();
    let Value::Obj(s) = i.call_export("Начало.СобратьСКартинкой", vec![Value::str(&png.to_string_lossy())]).unwrap_or_else(|e| panic!("{}", e.text)) else { panic!("no document") };
    std::fs::remove_file(&png).unwrap();
    let sheet = registr::sheet::sheet(&s).unwrap();
    {
        let d = sheet.data.borrow();
        assert_eq!(cells(&s), [vec!["Шапка", "Колонка 2", "Колонка 3"], vec!["Группа 1"], vec!["Строка 1"], vec!["Строка 2"], vec!["Строка 3"], vec!["Группа 2"], vec!["Строка 1"], vec!["Строка 2"], vec!["Строка 3", "Справа", "Ещё"]]);
        assert_eq!(d.rows.iter().map(|r| r.level).collect::<Vec<_>>(), [None, Some(0), Some(1), Some(1), Some(1), Some(0), Some(1), Some(1), Some(1)]);
        assert_eq!(sheet.folded.borrow().iter().copied().collect::<Vec<_>>(), [1, 5]);
        assert_eq!(d.breaks, [1]);
        let (a, b) = (&d.pictures[0], &d.pictures[1]);
        assert_eq!((a.name.as_str(), a.rows, a.cols, a.fit, a.image.as_ref().map(|i| i.width)), ("Лого", (0, 2), (1, 2), registr::picture::Fit::Keep, Some(2)));
        let lay = registr::pages::Lay::of(&d, &Default::default());
        // millimetres, as in 1C: an inch is 96 dots
        assert_eq!((b.name.as_str(), lay.frame(b).map(|x| x.round()), b.image.as_ref().map(|i| (i.width, i.height))), ("Р1", [48.0, 96.0, 96.0, 144.0], Some((32, 32))));
    }
    // folded rows are hidden in files; groups are an outline for Excel; the break makes two strips of pages
    let h = String::from_utf8(registr::sheet_out::save_sheet(sheet, "HTML", "").unwrap()).unwrap();
    assert!(h.matches("<img ").count() == 2 && h.matches("Группа ").count() == 2 && !h.contains("Строка 1"), "{h}");
    let x = registr::sheet_out::save_sheet(sheet, "XLSX", "").unwrap();
    let x = String::from_utf8_lossy(&x);
    assert!(x.contains("summaryBelow=\"0\"") && x.contains("outlineLevelRow=\"1\"") && x.contains("<row r=\"3\" hidden=\"1\" outlineLevel=\"1\">"), "{x}");
    // the pictures of Excel hang on cells, too: the logo keeps its proportions in the middle of the second column, the other is 48 pixels from the left edge
    assert!(x.contains("xl/media/image1.png") && x.contains("xl/media/image2.png") && x.contains("<drawing r:id=\"rId1\"/>"), "{x}");
    assert!(x.contains("<xdr:from><xdr:col>1</xdr:col><xdr:colOff>139382</xdr:colOff><xdr:row>0</xdr:row>") && x.contains("<xdr:from><xdr:col>0</xdr:col><xdr:colOff>457200</xdr:colOff>"), "{x}");
    let p = registr::pages::Paged::of(sheet, false);
    // only the rows that are seen are printed: the header and the two groups
    assert_eq!((p.across, p.pages.len(), p.pages[1].0.rows.len(), p.pages[1].0.rows[0].cells[&0].text.as_str(), p.pages[0].0.pictures.len(), p.pages[1].0.pictures.len()), (2, 2, 3, "Колонка 3", 2, 0));
    sheet.folded.borrow_mut().clear();
    let p = registr::pages::Paged::of(sheet, false);
    assert_eq!((p.pages.len(), p.pages[1].0.rows[8].cells[&0].text.as_str(), p.pages[1].0.rows[8].cells.len()), (2, "Ещё", 1));
    assert!(registr::sheet_out::save_sheet(sheet, "PDF", "").unwrap().starts_with(b"%PDF"));
}
/// A 2x2 PNG with one clear pixel.
fn logo() -> Vec<u8> {
    fn crc(d: &[u8]) -> u32 { !d.iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 })) }
    let raw = [0, 255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 0, 255, 255, 0, 0, 0, 0];
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |name: &[u8], body: &[u8]| { out.extend((body.len() as u32).to_be_bytes()); let mut c = name.to_vec(); c.extend(body); out.extend(&c); out.extend(crc(&c).to_be_bytes()) };
    chunk(b"IHDR", &[0, 0, 0, 2, 0, 0, 0, 2, 8, 6, 0, 0, 0]);
    chunk(b"IDAT", &registr::zlib::deflate(&raw));
    chunk(b"IEND", &[]);
    out
}
#[test]
fn modules_ask_about_the_configuration() {
    let i = base();
    let Value::Str(t) = i.call_export("Начало.ОписатьКонфигурацию", vec![]).unwrap() else { panic!() };
    assert_eq!(t.lines().collect::<Vec<_>>(), ["Клиенты Товары", "Клиент Срочный ПричинаСрочности СуммаДокумента Комментарий", "Товар Количество Цена Сумма", "Продажи по клиентам", "Русский=ru Узбекский=uz", "Да", "Документ.Заказ.ТабличнаяЧасть.Товары.Реквизит.Цена Число", "Нет", "Да Да"]);
}
#[test]
fn a_receipt_reads_the_rows_of_a_document_as_a_field() {
    let i = base();
    let Value::Str(t) = i.call_export("Начало.СобратьЧек", vec![]).unwrap() else { panic!() };
    assert_eq!(&*t, "ООО «Восток»;Кольцо=4500;1;24 декабря 2026 г.|2026 декабрь|четверг, 24 дек|10:05:00");
}
fn report(i: &Interp, variant: &str, client: Value) -> Rc<Obj> { let Value::Obj(s) = i.call_export("Начало.СобратьОтчет", vec![Value::str(variant), client]).unwrap_or_else(|e| panic!("{}", e.text)) else { panic!("no document") }; s }
#[test]
fn a_report_is_composed_by_its_schema() {
    let i = base();
    let s = report(&i, "Основной", Value::Undefined);
    assert_eq!(cells(&s), [vec!["Анализ продаж"], vec!["Параметры: Период: 01.01.2025 - 31.12.2025"], vec![], vec!["Клиент", "Показатели", "Доля, %"], vec!["Заказ", "Количество", "Сумма"],
        vec!["ООО «Восток»", "4,00", "6000,00", "66,67"], vec!["Заказ 000003 от 03.05.2025 10:00:00", "3,00", "4500,00", "50"], vec!["Заказ 000001 от 01.05.2025 10:00:00", "1,00", "1500,00", "16,67"],
        vec!["ИП Каримов", "2,00", "3000,00", "33,33"], vec!["Заказ 000002 от 02.05.2025 10:00:00", "2,00", "3000,00", "33,33"], vec!["Итого", "6,00", "9000,00", "100"]]);
    {
        let d = registr::sheet::sheet(&s).unwrap().data.borrow().clone();
        // the condition colours only the sums from 4500, not the total
        let colour = |r: usize| d.rows[r].cells[&2].style.fore;
        assert_eq!([colour(5), colour(6), colour(7), colour(10)], [Some([0, 0x80, 0x5A]), Some([0, 0x80, 0x5A]), None, None]);
        assert_eq!((d.rows[3].cells[&1].span, d.rows[3].cells[&3].span, d.rows[6].cells[&0].style.indent), ((1, 0), (0, 1), 1));
        assert!(matches!(d.rows[6].cells[&0].details, Some(Value::Ref(..))));
    }
    let s = report(&i, "Таблица", Value::Undefined);
    assert_eq!(cells(&s)[2..], [vec!["Клиент", "Кольцо", "Итого"], vec!["Сумма", "Количество", "Сумма", "Количество"], vec!["ИП Каримов", "3000,00", "2,00", "3000,00", "2,00"], vec!["ООО «Восток»", "6000,00", "4,00", "6000,00", "4,00"], vec!["Итого", "9000,00", "6,00", "9000,00", "6,00"]]);
    // a filter of the user goes to the query, a field of the query is added when it is chosen
    let s = report(&i, "Список", find(&i, "Клиенты", "ИП Каримов"));
    assert_eq!(cells(&s), [vec!["Параметры: Период: 01.01.2025 - 31.12.2025"], vec!["Отбор: Клиент Равно \"ИП Каримов\""], vec![], vec!["Товар", "Товар.Цена", "Средняя цена"], vec!["Кольцо", "1500,00", "1500,00"], vec!["Итого", "1500,00"]]);
}
#[test]
fn a_module_builds_a_schema_of_its_own() {
    let i = base();
    let v = i.call_export("Начало.СобратьСвоюСхему", vec![]).unwrap_or_else(|e| panic!("{}", e.text));
    assert_eq!(v.text().replace('\u{a0}', ""), "04.2026 Самарканд 1000; 04.2026 Ташкент 500; 01.2026 Ташкент 300; 01.2026 Самарканд 200");
}
#[test]
fn data_sets_without_a_link_go_to_groups_of_their_own() {
    let i = base();
    let v = i.call_export("Начало.СобратьНаборыБезСвязи", vec![]).unwrap_or_else(|e| panic!("{}", e.text));
    assert_eq!(v.text().replace('\u{a0}', ""), "Город0 200/; Город1 400/; Статья0 /2; Статья1 /4");
}
/// A dynamic list has no last row: what is far down is read when it is seen.
#[test]
fn a_long_list_is_read_by_parts() {
    let i = base();
    let mark: String = i.cfg.objects[meta(&i, "Заказ")].uuid.iter().map(|b| format!("{b:02x}")).collect();
    i.db.batch(&format!("WITH RECURSIVE n(k) AS (SELECT 1 UNION ALL SELECT k + 1 FROM n WHERE k < 3000) INSERT INTO \"Документ_Заказ\"(\"Ссылка\", \"Номер\", \"Дата\", \"Проведен\", \"ПометкаУдаления\") SELECT CAST(x'{mark}' || printf('%016d', k) AS BLOB), printf('Я%05d', k), 63000000000 + k / 50, 0, 0 FROM n")).unwrap();
    let f = i.open_named("Документ.Заказ.ФормаСписка", &Value::Undefined).unwrap().unwrap();
    assert!(i.show_form(&f).unwrap());
    let t = item(&f, "Список");
    assert_eq!((i.count_rows(&f, t).unwrap(), i.list_cut(&f, t)), (3003, true));
    // the last page first, then all of them: no row is lost and none comes twice
    assert_eq!(text(&i, &f, "СписокНомер", Some(3002)), "Я00001");
    let all: std::collections::HashSet<String> = (0..3003).map(|k| text(&i, &f, "СписокНомер", Some(k))).collect();
    assert_eq!(all.len(), 3003);
    i.stand(&f, t, Some(2500)).unwrap();
    assert!(matches!(i.current_ref(&f, t).unwrap(), Value::Ref(..)));
    i.find_in(&f, t, "я0277");
    assert_eq!((i.count_rows(&f, t).unwrap(), text(&i, &f, "СписокНомер", Some(9))), (10, "Я02770".into()));
}
