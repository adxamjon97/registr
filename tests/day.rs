//! One working day of a small shop with the configuration `examples/savdo`: from an empty base to a copy of it.
//! It goes the way of a person: forms, buttons, reports, the printed page; nothing is written past them.
use registr::form::{Ask, form};
use registr::interp::Interp;
use registr::keep;
use registr::objects::Obj;
use registr::report::{Report, Span, Unit};
use registr::ui::{self, Edit, Form};
use registr::users::{Login, WRONG};
use registr::value::Value;
use std::path::{Path, PathBuf};
use std::rc::Rc;

fn root() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo") }
struct Folder(PathBuf);
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn folder(name: &str) -> Folder { let d = std::env::temp_dir().join(format!("registr-day-{name}-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); Folder(d) }
impl Folder { fn at(&self, n: &str) -> String { self.0.join(n).to_string_lossy().into() } }
fn meta(i: &Interp, kind: &str, name: &str) -> usize { i.cfg.objects.iter().position(|o| o.kind.ru() == kind && o.name == name).unwrap() }
fn enter(base: &str, name: &str, password: &str) -> Result<Interp, String> { Interp::open_as(&root(), base, Login::Name { name: name.into(), password: password.into() }) }
fn asked(i: &Interp, q: &str) -> Vec<String> { ui::query(i, q).unwrap().rows.iter().map(|r| r.iter().map(|v| ui::show(i, v).replace('\u{a0}', "")).collect::<Vec<_>>().join("|")).collect() }
fn found(i: &Interp, table: &str, name: &str) -> Value { ui::query(i, &format!("ВЫБРАТЬ Т.Ссылка ИЗ Справочник.{table} КАК Т ГДЕ Т.Наименование = \"{name}\"")).unwrap().rows[0][0].clone() }
fn num(n: &str) -> Value { Value::Num(n.parse().unwrap()) }

/// An item of a catalog in the form that the window makes itself.
fn card(i: &Interp, catalog: &str, fields: &[(&str, &str)]) {
    let mut f = Form::open(i, meta(i, "Справочник", catalog), None).unwrap();
    for (name, text) in fields {
        let k = f.fields.iter().position(|f| f.name == *name).unwrap_or_else(|| panic!("нет поля {name}"));
        f.cells[k].edit = if f.fields[k].ty.refs.is_empty() { Edit::Text((*text).into()) } else { { let w = f.wish(i, None, &f.fields[k]); Edit::Pick(Some(i.offer(&w, text, 20).unwrap().into_iter().find(|c| c.text == *text).unwrap())) } };
    }
    assert!(f.write(i, None), "{:?}", f.error);
}
fn item(f: &Rc<Obj>, name: &str) -> usize { form(f).items.borrow().iter().position(|i| i.name == name).unwrap_or_else(|| panic!("нет элемента {name}")) }
fn text(i: &Interp, f: &Rc<Obj>, name: &str, row: Option<usize>) -> String { i.show_text(f, item(f, name), row).replace('\u{a0}', "") }
fn new_document(i: &Interp, name: &str) -> Rc<Obj> {
    assert!(i.object_form(meta(i, "Документ", name), None).unwrap());
    i.asks.borrow_mut().drain(..).find_map(|a| if let Ask::Open(f) = a { Some(f) } else { None }).unwrap()
}
fn goods(i: &Interp, f: &Rc<Obj>, rows: &[(&str, &str, &str)]) {
    let t = item(f, "Товары");
    for (k, (name, n, price)) in rows.iter().enumerate() {
        if i.count_rows(f, t).unwrap() <= k { assert!(i.add_row(f, t, false).unwrap()); }
        i.enter(f, item(f, "ТоварыТовар"), Some(k), found(i, "Товары", name)).unwrap();
        i.enter(f, item(f, "ТоварыКоличество"), Some(k), num(n)).unwrap();
        if !price.is_empty() { i.enter(f, item(f, "ТоварыЦена"), Some(k), num(price)).unwrap(); }
    }
}
fn post(i: &Interp, f: &Rc<Obj>) -> Result<(), String> {
    let r = i.command(f, &format!("Form.StandardCommand.{}", i.standard(f)[0].0)).map_err(|x| x.to_string());
    let said = i.messages.borrow_mut().drain(..).collect::<Vec<_>>().join("\n").replace('\u{a0}', "");
    if form(f).open.get() { Err(if said.is_empty() { r.err().unwrap_or_default() } else { said }) } else { r }
}
fn report(i: &Interp, name: &str, variant: &str) -> Vec<String> {
    let r = Report::open(i, meta(i, "Отчет", name)).unwrap().unwrap();
    let mut s = r.setup(i, variant).unwrap();
    if s.span.is_some() { s.span = Some(Span::of(Unit::Day, registr::value::now())) }
    let d = r.compose(i, &s).unwrap_or_else(|x| panic!("{name}: {x}")).data();
    d.rows.iter().map(|r| r.cells.values().map(|c| c.text.replace('\u{a0}', "")).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("|")).filter(|t| !t.is_empty()).collect()
}
fn all_reports(i: &Interp) -> Vec<Vec<String>> { vec![report(i, "ОстаткиТоваров", "ПоСкладам"), report(i, "АнализПродаж", "ПоТоварам"), report(i, "РасчетыСКонтрагентами", "Основной")] }
/// What the office does in the morning: the users, the catalogs, the first goods.
fn morning(base: &str) {
    let i = Interp::open(&root(), base).unwrap();
    // the first user must be able to add the others
    assert!(i.add_user("Лола", "", &["Продавец"]).unwrap_err().to_string().contains("Администрирование"));
    i.add_user("Директор", "Ключ-1", &["Администратор"]).unwrap();
    drop(i);
    assert_eq!(enter(base, "Директор", "").err().unwrap(), WRONG);
    let i = enter(base, "директор", "Ключ-1").unwrap();
    i.add_user("Лола", "Ключ-2", &["Продавец"]).unwrap();
    card(&i, "Единицы", &[("Наименование", "шт")]);
    card(&i, "Склады", &[("Наименование", "Основной")]);
    card(&i, "Товары", &[("Наименование", "Чай черный"), ("Единица", "шт"), ("Цена", "25000")]);
    card(&i, "Товары", &[("Наименование", "Сахар"), ("Единица", "шт"), ("Цена", "14 500,50")]);
    card(&i, "Контрагенты", &[("Наименование", "ООО Поставка"), ("ИНН", "123456789")]);
    let f = new_document(&i, "Поступление");
    assert_eq!(text(&i, &f, "Склад", None), "Основной");
    i.enter(&f, item(&f, "Контрагент"), None, found(&i, "Контрагенты", "ООО Поставка")).unwrap();
    goods(&i, &f, &[("Чай черный", "10", "18000"), ("Сахар", "3", "10000")]);
    assert_eq!(text(&i, &f, "СуммаДокумента", None), "210000,00");
    post(&i, &f).unwrap();
}

#[test]
fn a_working_day() {
    let d = folder("whole");
    let base = d.at("savdo.db");
    morning(&base);

    // the seller: sees the goods and may not change them, sells, takes the money
    let i = enter(&base, "Лола", "Ключ-2").unwrap();
    assert!(!ui::sections(&i).iter().flat_map(|s| &s.1).any(|m| i.cfg.objects[*m].name == "Поступление"));
    // the role opens two of the sections
    assert_eq!(registr::sections::interface(&i).iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["Продажи", "Склад", "Все объекты"]);
    let mut f = Form::open(&i, meta(&i, "Справочник", "Товары"), Some(match found(&i, "Товары", "Сахар") { Value::Ref(_, id) => id, _ => panic!() })).unwrap();
    let k = f.fields.iter().position(|f| f.name == "Цена").unwrap();
    f.cells[k].edit = Edit::Text("1".into());
    assert!(!f.write(&i, None));
    card(&i, "Контрагенты", &[("Наименование", "ИП Каримов"), ("Телефон", "+998 90 123 45 67")]);

    let f = new_document(&i, "Реализация");
    i.enter(&f, item(&f, "Контрагент"), None, found(&i, "Контрагенты", "ИП Каримов")).unwrap();
    goods(&i, &f, &[("Чай черный", "4", ""), ("Сахар", "5", "")]);
    assert_eq!(text(&i, &f, "ТоварыЦена", Some(1)), "14500,50");
    assert_eq!(text(&i, &f, "СуммаДокумента", None), "172502,50");
    // there are only three: it is not posted, nothing is moved, the form stays with what was entered
    assert_eq!(post(&i, &f).unwrap_err(), "Товара «Сахар» не хватает: нужно 5, на складе 3");
    // the message leads to its field, in the row it is about
    let marks: Vec<_> = i.marks.borrow_mut().drain(..).collect();
    let [m] = &marks[..] else { panic!("{marks:?}") };
    let (k, row) = i.marked(&f, m).unwrap();
    assert_eq!((form(&f).items.borrow()[k].name.as_str(), text(&i, &f, "ТоварыТовар", row)), ("ТоварыКоличество", "Сахар".to_string()));
    assert_eq!(asked(&i, "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ РегистрНакопления.Продажи КАК П"), ["0"]);
    i.enter(&f, item(&f, "ТоварыКоличество"), Some(1), num("2")).unwrap();
    assert_eq!(text(&i, &f, "СуммаДокумента", None), "129001,00");
    // the paper: the form writes the document itself
    i.press(&f, item(&f, "Накладная")).unwrap();
    let paper = i.asks.borrow_mut().drain(..).find_map(|a| if let Ask::Sheet { sheet, .. } = a { Some(sheet) } else { None }).expect("накладная");
    let paper = registr::sheet::sheet(&paper).unwrap();
    let t = registr::sheet_out::text(&paper.data.borrow()).replace('\u{a0}', " ");
    for x in ["Накладная № 1 от", "Покупатель: ИП Каримов", "Чай черный\tшт\t4\t25 000,00\t100 000,00", "Всего:\t129 001,00", "Сто двадцать девять тысяч один сум"] { assert!(t.contains(x), "нет «{x}» в\n{t}"); }
    let pdf = registr::sheet_out::save_sheet(paper, "PDF", "Накладная").unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    post(&i, &f).unwrap();
    assert_eq!(asked(&i, "ВЫБРАТЬ П.Товар.Наименование, П.Количество, П.Сумма, П.Себестоимость ИЗ РегистрНакопления.Продажи КАК П УПОРЯДОЧИТЬ ПО П.НомерСтроки"), ["Чай черный|4|100000|72000", "Сахар|2|29001|20000"]);

    let f = new_document(&i, "Оплата");
    assert_eq!(text(&i, &f, "ВидОплаты", None), "От покупателя");
    i.enter(&f, item(&f, "Контрагент"), None, found(&i, "Контрагенты", "ИП Каримов")).unwrap();
    // without the sum it is not accepted
    assert!(post(&i, &f).unwrap_err().contains("Сумма"));
    i.enter(&f, item(&f, "Сумма"), None, num("100000")).unwrap();
    post(&i, &f).unwrap();
    // debts are not for the seller
    assert!(Report::open(&i, meta(&i, "Отчет", "РасчетыСКонтрагентами")).and_then(|r| { let r = r.unwrap(); let s = r.setup(&i, "Основной")?; r.compose(&i, &s) }).is_err());
    drop(i);

    // the evening: reports, and a copy while the base is open
    let i = enter(&base, "Директор", "Ключ-1").unwrap();
    let was = all_reports(&i);
    println!("{was:#?}");
    let ends = |r: &[String], x: &[&str]| for x in x { assert!(r.iter().any(|r| r == x), "нет «{x}» в {r:#?}") };
    ends(&was[0], &["Чай черный|6,000|108000,00", "Сахар|1,000|10000,00", "Итого|7,000|118000,00"]);
    ends(&was[1], &["Чай черный|4,000|100000,00|72000,00|28000,00", "Сахар|2,000|29001,00|20000,00|9001,00", "Итого|6,000|129001,00|92000,00|37001,00"]);
    ends(&was[2], &["ИП Каримов|129001,00|100000,00|29001,00", "ООО Поставка|210000,00|-210000,00"]);
    let copy = d.at("copy.db");
    let c = keep::save(&base, &copy).unwrap();
    assert!(c.tables > 10 && c.bytes > 0);

    // the next morning somebody spoils the base; it is put back
    let f = new_document(&i, "Поступление");
    i.enter(&f, item(&f, "Контрагент"), None, found(&i, "Контрагенты", "ООО Поставка")).unwrap();
    goods(&i, &f, &[("Сахар", "1000", "1")]);
    post(&i, &f).unwrap();
    assert_ne!(all_reports(&i), was);
    assert!(keep::restore(&copy, &base).unwrap_err().contains("закройте"));
    drop(i);
    let old = keep::restore(&copy, &base).unwrap().1.unwrap();
    let i = enter(&base, "Директор", "Ключ-1").unwrap();
    assert_eq!(all_reports(&i), was);
    // what was there is not lost
    assert_ne!(all_reports(&enter(old.to_str().unwrap(), "Директор", "Ключ-1").unwrap()), was);
    // and the work goes on
    let f = new_document(&i, "Реализация");
    i.enter(&f, item(&f, "Контрагент"), None, found(&i, "Контрагенты", "ИП Каримов")).unwrap();
    goods(&i, &f, &[("Сахар", "1", "")]);
    post(&i, &f).unwrap();
}
#[test]
fn a_copy_is_whole_or_there_is_none() {
    let d = folder("copy");
    let (base, copy) = (d.at("savdo.db"), d.at("copy.db"));
    assert!(keep::save(&base, &copy).unwrap_err().contains("Нет файла"));
    morning(&base);
    keep::save(&base, &copy).unwrap();
    assert!(keep::save(&base, &copy).unwrap_err().contains("уже есть"));
    let good = std::fs::read(&copy).unwrap();
    keep::check(&copy).unwrap();
    assert!(good == std::fs::read(&copy).unwrap(), "взгляд на копию меняет ее");

    // a spoiled page, a short file, something else: the base stays as it is
    let bad = d.at("bad.db");
    let mut b = good.clone();
    let half = b.len() / 2;
    b[half..half + 4096].fill(0xAA);
    std::fs::write(&bad, &b).unwrap();
    assert!(keep::restore(&bad, &base).unwrap_err().contains("поврежден"));
    std::fs::write(&bad, &good[..half]).unwrap();
    assert!(keep::restore(&bad, &base).unwrap_err().contains("поврежден"));
    std::fs::write(&bad, "не база, а письмо о ней").unwrap();
    assert!(keep::restore(&bad, &base).unwrap_err().contains("не файл базы"));
    assert!(keep::restore(&base, &base).unwrap_err().contains("один и тот же"));
    assert_eq!(asked(&enter(&base, "Директор", "Ключ-1").unwrap(), "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Документ.Поступление КАК П"), ["1"]);
    // no drafts are left
    let left: Vec<String> = std::fs::read_dir(&d.0).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.contains("tmp") || n.contains(".old")).collect();
    assert_eq!(left, Vec::<String>::new());
    // into a place where there is nothing yet
    let new = d.at("new.db");
    assert_eq!(keep::restore(&copy, &new).unwrap().1, None);
    assert!(enter(&new, "Лола", "Ключ-2").is_ok());
}
/// A long list and a long choice are looked through in the base, not in the rows already read.
#[test]
fn what_is_far_down_is_found() {
    let d = folder("far");
    let i = Interp::open(&root(), &d.at("savdo.db")).unwrap();
    let who = meta(&i, "Справочник", "Контрагенты");
    i.db.begin().unwrap();
    for k in 0..700 { card(&i, "Контрагенты", &[("Наименование", &format!("Клиент {k:03}{}", if k == 650 { " 100%_[Ёлка]" } else { "" }))]); }
    i.db.commit().unwrap();
    let names = |find: &str| ui::choices_of(&i, who, find).unwrap().into_iter().map(|c| c.text).collect::<Vec<_>>();
    assert!(!ui::choices(&i, who).unwrap().iter().any(|c| c.text == "Клиент 699"));
    assert_eq!(names("клиент 699"), ["Клиент 699"]);
    for t in ["100%", "%_[", "ёлка]"] { assert_eq!(names(t), ["Клиент 650 100%_[Ёлка]"], "{t}"); }
    assert!(names("%%").is_empty());
    assert!(ui::list(&i, who).unwrap().cut);
    let t = ui::search(&i, who, " клиент 69").unwrap();
    assert_eq!((t.rows.len(), t.cut), (10, false));

    // a document: by its number, customer, day, sum
    card(&i, "Склады", &[("Наименование", "Основной")]);
    card(&i, "Единицы", &[("Наименование", "шт")]);
    card(&i, "Товары", &[("Наименование", "Чай"), ("Единица", "шт"), ("Цена", "25000")]);
    let f = new_document(&i, "Поступление");
    i.enter(&f, item(&f, "Контрагент"), None, found(&i, "Контрагенты", "Клиент 699")).unwrap();
    goods(&i, &f, &[("Чай", "2", "1250,5")].map(|x| (x.0, x.1, "1250.5")));
    post(&i, &f).unwrap();
    let doc = meta(&i, "Документ", "Поступление");
    let row = ui::list(&i, doc).unwrap().rows.remove(0);
    let day = row.iter().find(|c| c.contains('.')).unwrap().split(' ').next().unwrap().to_string();
    for t in ["иент 699", "2501", "2 501,00", "основ", &day, "00001"] { assert_eq!(ui::search(&i, doc, t).unwrap().rows.len(), 1, "{t}"); }
    for t in ["иент 698", "2502", "01.01.2001", "нет такого"] { assert_eq!(ui::search(&i, doc, t).unwrap().rows.len(), 0, "{t}"); }
}
