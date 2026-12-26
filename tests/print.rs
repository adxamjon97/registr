//! Page setup of a spreadsheet document from the language: paper, margins, headers, repeated rows, ends of pages, printing.
use registr::interp::Interp;
use registr::objects::Obj;
use registr::pages::{Paged, Scale, Setup, picked, turned, turned_on};
use registr::sheet::sheet;
use registr::value::Value;
use std::path::Path;
use std::rc::Rc;

fn base() -> Interp { Interp::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/jobs"), ":memory:").unwrap() }
fn run(i: &Interp, text: &str) -> Result<Value, String> { i.call_export("Задания.Пуск", vec![Value::str(text)]).map_err(|x| x.text.clone()) }
fn ok(i: &Interp, text: &str) -> String { let v = run(i, text).unwrap_or_else(|x| panic!("{text}: {x}")); i.text(&v).unwrap().replace('\u{a0}', "") }
fn doc(i: &Interp, text: &str) -> Rc<Obj> { match run(i, text).unwrap_or_else(|x| panic!("{text}: {x}")) { Value::Obj(o) => o, _ => panic!("no document") } }
fn pages(o: &Rc<Obj>) -> Paged { let s = sheet(o).unwrap(); Paged::of(s, turned(s)) }
/// The first cells of the rows of a page.
fn first(p: &Paged, page: usize) -> Vec<String> { p.pages[page].0.rows.iter().map(|r| r.cells.values().next().map_or(String::new(), |c| c.text.clone())).collect() }
/// `Обл`: an area with a row 20 pixels high.
const AREA: &str = "Обл = Новый ТабличныйДокумент; Обл.Область(\"R1C1\").Текст = \"строка\"; Обл.Область(\"R1C1\").ВысотаСтроки = 15; ";

#[test]
fn paper_margins_and_headers_are_as_the_document_says() {
    let i = base();
    let o = doc(&i, "Т = Новый ТабличныйДокумент; Т.Область(\"R1C1\").Текст = \"тело\";
        Т.РазмерСтраницы = \"а5\"; Т.ПолеСлева = 20; Т.ПолеСверху = 5; Т.ПолеСправа = 10; Т.ПолеСнизу = 10; Т.РазмерКолонтитулаСверху = 7;
        К = Т.ВерхнийКолонтитул; К.Выводить = Истина; К.ТекстСлева = \"ООО «Ромашка»\"; К.ТекстВЦентре = \"[&НомерСтраницы]/[&СтраницВсего] [&иное]\"; К.Шрифт = Новый Шрифт(\"Arial\", 9, Истина);
        Т.Footer.Enabled = Истина; Т.Footer.RightText = \"[&Дата] [&Время]\"; Т.Footer.StartPage = 2;
        Т.Область(\"R1C1\").Текст = \"тело\"; Т.ВывестиГоризонтальныйРазделительСтраниц(); Т.Область(\"R2C1\").Текст = \"хвост\"; Р = Т");
    let mut p = pages(&o);
    p.now = registr::value::make_date(2026, 12, 25, 9, 5, 7);
    // 148 x 210 mm; the table begins under the header, though the margin is smaller
    assert_eq!((p.paper.name, p.size(), p.pages.len()), ("A5", (559.0, 794.0), 2));
    let e = p.paper.edge;
    assert!((e[0] - 75.59).abs() < 0.01 && e[1] > 7.0 * 96.0 / 25.4 + 12.0 && e[1] < 50.0 && e[3] > 37.8 + 12.0 && e[3] < 60.0, "{e:?}");
    let m = p.marks(0);
    assert_eq!(m.iter().map(|m| (m.text.as_str(), m.side)).collect::<Vec<_>>(), [("ООО «Ромашка»", 0), ("1/2 [&иное]", 1)]);
    assert!(m[0].font.bold && m[0].font.size == 9.0 && (m[0].y - 26.46).abs() < 0.01 && m[0].x == e[0]);
    assert_eq!(p.marks(1).iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["ООО «Ромашка»", "2/2 [&иное]", "25.12.2026 09:05:07"]);
    // nobody has touched them: the number of the page stands under the table
    let o = doc(&i, "Т = Новый ТабличныйДокумент; Т.Область(\"R1C1\").Текст = \"тело\"; Р = Т");
    assert_eq!(pages(&o).marks(0)[0].text, "1 из 1");
    // a size of its own
    let o = doc(&i, "Т = Новый ТабличныйДокумент; Т.Область(\"R1C1\").Текст = \"тело\"; Т.РазмерСтраницы = \"Custom\"; Т.ШиринаСтраницы = 100; Т.ВысотаСтраницы = 50; Т.ОриентацияСтраницы = ОриентацияСтраницы.Портрет; Р = Т");
    assert_eq!((pages(&o).paper.mm, pages(&o).size()), ((100.0, 50.0), (378.0, 189.0)));
    assert!(run(&i, "Т = Новый ТабличныйДокумент; Т.ВерхнийКолонтитул = \"текст\"").is_err());
    assert_eq!(ok(&i, "Т = Новый ТабличныйДокумент; Т.НижнийКолонтитул.ТекстСлева = \"а\"; К = ПолучитьИзВременногоХранилища(ПоместитьВоВременноеХранилище(Т)); Р = К.НижнийКолонтитул.ТекстСлева + ТипЗнч(К.НижнийКолонтитул)"), "аКолонтитултабличногодокумента");
}
#[test]
fn the_scale_is_the_one_of_the_document() {
    let i = base();
    // ten columns of 10 characters: 700 pixels
    let make = |more: &str| pages(&doc(&i, &format!("Т = Новый ТабличныйДокумент; Для Н = 1 По 10 Цикл Т.Область(1, Н).Текст = \"к\" + Н; Т.Область(1, Н).ШиринаКолонки = 10; КонецЦикла; Т.ОриентацияСтраницы = ОриентацияСтраницы.Портрет; {more} Р = Т")));
    let p = make("Т.МасштабПечати = 50;");
    assert_eq!((p.scale, p.across), (0.5, 1));
    // 704 pixels hold five columns of 140
    let p = make("Т.МасштабПечати = 200;");
    assert_eq!((p.scale, p.across, p.pages[1].0.rows[0].cells[&0].text.as_str()), (2.0, 2, "к6"));
    // fitted to the width: never bigger than it is
    let p = make("Т.МасштабПечати = 200; Т.АвтоМасштаб = Истина; Т.РазмерСтраницы = \"A6\";");
    assert!(p.across == 1 && (p.scale - (397.0 - 90.0) / 700.0).abs() < 0.001, "{}", p.scale);
}
#[test]
fn rows_and_columns_are_repeated_on_every_page() {
    let i = base();
    let o = doc(&i, &format!("{AREA} Т = Новый ТабличныйДокумент; Для Н = 1 По 120 Цикл Обл.Область(\"R1C1\").Текст = \"с\" + Н; Т.Вывести(Обл); Если Н = 115 Тогда Т.ВывестиГоризонтальныйРазделительСтраниц() КонецЕсли; КонецЦикла; Т.ПовторятьПриПечатиСтроки = Т.Область(\"R3:R4\"); Р = Т"));
    let p = pages(&o);
    // 1033 pixels: 51 rows of 20; after a break of the document the rows are repeated, too
    assert_eq!(p.pages.iter().map(|p| p.0.rows.len()).collect::<Vec<_>>(), [51, 51, 17, 7]);
    assert_eq!((first(&p, 0)[..4].join(" "), first(&p, 1)[..3].join(" "), first(&p, 3)[..3].join(" ")), ("с1 с2 с3 с4".into(), "с3 с4 с52".into(), "с3 с4 с116".into()));
    let s = "Т = Новый ТабличныйДокумент; Для Н = 1 По 10 Цикл Т.Область(1, Н).Текст = \"к\" + Н; Т.Область(1, Н).ШиринаКолонки = 20; КонецЦикла; Т.ОриентацияСтраницы = ОриентацияСтраницы.Портрет; Т.МасштабПечати = 100; Т.ПовторятьПриПечатиСтолбцы = Т.Область(\"C2\"); ";
    let p = pages(&doc(&i, &format!("{s} Р = Т")));
    // five columns of 140 pixels, then the second one and four more
    let row = |k: usize| p.pages[k].0.rows[0].cells.values().map(|c| c.text.clone()).collect::<Vec<_>>().join(" ");
    assert_eq!((p.pages.len(), row(0), row(1), row(2)), (3, "к1 к2 к3 к4 к5".into(), "к2 к6 к7 к8 к9".into(), "к2 к10".into()));
    assert_eq!(ok(&i, &format!("{s} Р = Т.ПовторятьПриПечатиКолонки.Имя; Т.ПовторятьПриПечатиКолонки = Неопределено; Р = Р + Т.ПовторятьПриПечатиКолонки")), "C2:C2");
}
#[test]
fn a_module_learns_whether_an_area_fits() {
    let i = base();
    let fill = |after: &str| format!("{AREA} Т = Новый ТабличныйДокумент; Т.Вывести(Обл); Т.ПовторятьПриПечатиСтроки = Т.Область(\"R1\"); Конец = Новый Массив; Конец.Добавить(Обл); Конец.Добавить(Обл); Страниц = 1;
        Для Н = 1 По 160 Цикл Если Не Т.ПроверитьВывод(Конец) Тогда Т.ВывестиГоризонтальныйРазделительСтраниц(); Страниц = Страниц + 1; КонецЕсли; Т.Вывести(Обл); КонецЦикла; {after}");
    // the module counts the same pages as the printer: 50 rows on the first, 49 and the header on the others
    assert_eq!(ok(&i, &fill("Р = \"\" + Страниц + \"=\" + Т.КоличествоСтраниц()")), "4=4");
    assert_eq!(pages(&doc(&i, &fill("Р = Т"))).pages.iter().map(|p| p.0.rows.len()).collect::<Vec<_>>(), [50, 50, 50, 14]);
    // exactly to the end of the page and one more
    assert_eq!(ok(&i, &format!("{AREA} Т = Новый ТабличныйДокумент; Для Н = 1 По 50 Цикл Т.Вывести(Обл) КонецЦикла; Р = \"\" + Т.ПроверитьВывод(Обл); Т.Вывести(Обл); Р = Р + Т.ПроверитьВывод(Обл) + Т.КоличествоСтраниц(); Т.РазмерСтраницы = \"A3\"; Р = Р + Т.ПроверитьВывод(Обл)")), "ДаНет1Да");
    assert_eq!(ok(&i, "Обл = Новый ТабличныйДокумент; Обл.Область(\"R1C1\").Текст = \"к\"; Обл.Область(\"R1C1\").ШиринаКолонки = 40; Т = Новый ТабличныйДокумент; Т.ОриентацияСтраницы = ОриентацияСтраницы.Портрет; Т.Присоединить(Обл); Р = \"\" + Т.ПроверитьПрисоединение(Обл); Т.Присоединить(Обл); Р = Р + Т.ПроверитьПрисоединение(Обл); Т.ВывестиВертикальныйРазделительСтраниц(); Р = Р + Т.ПроверитьПрисоединение(Обл)"), "ДаНетДа");
}
#[test]
fn a_template_brings_its_page_setup() {
    let i = base();
    let p = std::env::temp_dir().join(format!("registr-setup-{}.xml", std::process::id()));
    std::fs::write(&p, "<document><height>1</height><printSettings><pageOrientation>Landscape</pageOrientation><paper>11</paper><scale>100</scale><copies>2</copies><topMargin>5</topMargin><printerName>чужой</printerName></printSettings></document>").unwrap();
    let d = registr::sheet::read(&i.cfg, &p).unwrap();
    std::fs::remove_file(p).unwrap();
    let s = registr::sheet::Sheet::new(d);
    let p = Paged::of(&s, turned(&s));
    // the printer of the one who made the template is not ours
    assert_eq!((p.wide, p.size(), p.paper.edge[1].round(), s.number("copies"), s.props.borrow().contains_key("имяпринтера")), (true, (794.0, 559.0), 19.0, 2, false));
}
#[test]
fn a_person_sets_up_the_printing() {
    assert_eq!((picked("", 3), picked("1-3, 5", 9), picked("5;1 2–3", 9), picked("4-", 5), picked("3-2,9", 5)), (vec![0, 1, 2], vec![0, 1, 2, 4], vec![0, 1, 2, 4], vec![3, 4], vec![1, 2]));
    assert!(picked("7", 3).is_empty() && picked("0", 3).is_empty() && picked("-", 3).is_empty());
    let i = base();
    let o = doc(&i, "Т = Новый ТабличныйДокумент; Для Н = 1 По 10 Цикл Т.Область(1, Н).Текст = \"к\" + Н; Т.Область(1, Н).ШиринаКолонки = 10; КонецЦикла; Т.ВывестиГоризонтальныйРазделительСтраниц(); Т.Область(\"R2C1\").Текст = \"б\"; Т.РазмерСтраницы = \"A5\"; Т.МасштабПечати = 50; Р = Т");
    let s = sheet(&o).unwrap();
    assert_eq!((Paged::of(s, false).paper.name, Paged::of(s, false).paper.scale()), ("A5", Some(Scale::Percent(50))));
    // his choice goes before the one of the document, which stays as it is
    let by = Setup { paper: Some("A3".into()), scale: Some(Scale::Percent(80)) };
    let p = Paged::set(s, false, &by);
    assert_eq!((p.paper.name, p.scale, turned_on(s, &by), turned_on(s, &Setup { paper: Some("A5".into()), scale: None })), ("A3", 0.8, false, true));
    let mut p = Paged::set(s, false, &Setup { scale: Some(Scale::Fit), ..Default::default() });
    assert!(p.paper.name == "A5" && p.across == 1 && p.paper.scale() == Some(Scale::Fit) && (p.scale - (559.0 - 90.0) / 700.0).abs() < 0.001);
    let count = |p: &Paged| { let f = String::from_utf8_lossy(&registr::pdf::write(p, "")).into_owned(); f.split("/Count ").nth(1).unwrap().chars().next().unwrap() };
    let all = count(&p);
    p.only = vec![0];
    assert_eq!((all, count(&p)), (char::from(b'0' + p.pages.len() as u8), '1'));
}
#[cfg(unix)]
#[test]
fn a_silent_service_does_not_hold_the_window() {
    use std::os::unix::fs::PermissionsExt;
    let d = std::env::temp_dir().join(format!("registr-print-slow-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    for (n, t) in [("lp", "#!/bin/sh\ncat > /dev/null\nsleep 4\necho 'lp: no paper' >&2\nexit 1\n"), ("lpstat", "#!/bin/sh\ncase $1 in -e) echo Касса;; esac\n")] { std::fs::write(d.join(n), t).unwrap(); std::fs::set_permissions(d.join(n), std::fs::Permissions::from_mode(0o755)).unwrap() }
    let i = base();
    i.picks.set(Some(|_| vec![]));
    *i.spool.borrow_mut() = registr::printer::Spool { lp: d.join("lp"), lpstat: d.join("lpstat") };
    let at = std::time::Instant::now();
    ok(&i, "Т = Новый ТабличныйДокумент; Т.Область(\"R1C1\").Текст = \"чек\"; Т.Напечатать(Истина)");
    assert!(at.elapsed().as_secs_f32() < 3.5);
    let Some(registr::form::Ask::Printing(x)) = i.asks.borrow_mut().pop() else { panic!("the answer comes later") };
    assert_eq!(x.recv().unwrap().unwrap_err(), "Принтер «Касса» не принял документ: no paper");
    std::fs::remove_dir_all(d).unwrap();
}
#[cfg(unix)]
#[test]
fn a_module_prints_without_a_question() {
    use std::os::unix::fs::PermissionsExt;
    let d = std::env::temp_dir().join(format!("registr-print-lang-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    // it only writes down what it was given
    for (n, t) in [("lp", format!("#!/bin/sh\necho \"$*\" > '{}/args'\ncat > /dev/null\n", d.display())), ("lpstat", "#!/bin/sh\ncase $1 in -e) echo Касса;; esac\n".into())] { std::fs::write(d.join(n), t).unwrap(); std::fs::set_permissions(d.join(n), std::fs::Permissions::from_mode(0o755)).unwrap() }
    let i = base();
    *i.spool.borrow_mut() = registr::printer::Spool { lp: d.join("lp"), lpstat: d.join("lpstat") };
    let text = "Т = Новый ТабличныйДокумент; Т.Область(\"R1C1\").Текст = \"чек\"; Т.КоличествоЭкземпляров = 2; Т.РазборПоКопиям = Ложь; Т.ИмяПринтера = \"ИМЯ\"; Т.Напечатать(РежимИспользованияДиалогаПечати.НеИспользовать)";
    ok(&i, &text.replace("ИМЯ", "Касса"));
    assert_eq!(std::fs::read_to_string(d.join("args")).unwrap().trim(), "-d Касса -n 2 -o collate=false -o media=A4 -o print-scaling=none -t Документ");
    assert!(i.asks.borrow().is_empty());
    assert!(run(&i, &text.replace("ИМЯ", "Другой")).unwrap_err().contains("Принтер «Другой» не найден. Есть: Касса"));
    std::fs::remove_dir_all(d).unwrap();
}
