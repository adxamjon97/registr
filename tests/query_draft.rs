//! A batch of queries by its parts, as the window of the query builder changes it.
use andoza::text;
use registr::query_draft::{Batch, Join, Query, Row, Sum, Table, Way, list, params, parted, test_of};

const REST: &str = text! {
    |ВЫБРАТЬ
    |  О.Товар КАК Товар,
    |  О.Остаток КАК Остаток
    |ПОМЕСТИТЬ ВТОстатки
    |ИЗ
    |  РегистрНакопления.ОстаткиТоваров.Остатки(, Склад = &Склад) КАК О
    |;
    |
    |////////////////////////////////////////////////////////////////////////////////
    |ВЫБРАТЬ
    |  Т.Наименование КАК Товар,
    |  СУММА(О.Остаток) КАК Остаток,
    |  Т.Цена КАК Цена
    |ИЗ
    |  Справочник.Номенклатура КАК Т
    |    ЛЕВОЕ СОЕДИНЕНИЕ ВТОстатки КАК О
    |    ПО (О.Товар = Т.Ссылка)
    |
    |СГРУППИРОВАТЬ ПО
    |  Т.Наименование,
    |  Т.Цена
    |
    |ИМЕЮЩИЕ
    |  СУММА(О.Остаток) > 0
    |
    |УПОРЯДОЧИТЬ ПО
    |  Товар
};

fn read(x: &str) -> Batch { Batch::read(x).unwrap_or_else(|e| panic!("{e}\n{x}")) }
fn one(x: &str) -> Query { read(x).items.remove(0).query }
#[track_caller]
fn is(q: &Query, x: &str) { assert_eq!(q.text().unwrap(), x) }
fn row(q: &Query, expr: &str) -> Row { q.rows(0).into_iter().find(|r| r.expr == expr).unwrap() }

#[test]
fn text_without_changes_stays() {
    for x in [REST, "  выбрать т.цена, 2 из справочник.номенклатура т -- \"нет\"".split(" --").next().unwrap(), text! {
        |// сначала
        |ВЫБРАТЬ
        |  А.Б, // поле
        |  1
        |ИЗ
        |  ВТ А;
        |
        |УНИЧТОЖИТЬ ВТ // всё
        |
    },
        "ВЫБРАТЬ 1 КАК Х ОБЪЕДИНИТЬ ВЫБРАТЬ 2 КАК У", "ВЫБРАТЬ ПЕРВЫЕ 5 РАЗЛИЧНЫЕ А.Х ИЗ (ВЫБРАТЬ 1 КАК Х) КАК А ГДЕ А.Х В (1, 2) ИТОГИ СУММА(Х) ПО ОБЩИЕ"] {
        assert_eq!(read(x).text().unwrap(), x);
    }
}
#[test]
fn text_out_of_reach_is_refused() {
    let why = |x: &str| Batch::read(x).unwrap_err();
    assert!(why("ВЫБРАТЬ 1 {ГДЕ 1 = 1}").contains("скобках") || !why("ВЫБРАТЬ 1 {ГДЕ 1 = 1}").is_empty());
    for x in ["ВЫБРАТЬ", "ВЫБРАТЬ Т.А ИЗ", "", "УДАЛИТЬ ВСЕ"] { assert!(!why(x).is_empty()) }
}
#[test]
fn only_changed_query_is_printed_anew() {
    let x = "выбрать 1 как Х поместить ВТ; // своё\nвыбрать В.Х из ВТ как В";
    let mut b = read(x);
    b.items[1].query.add_field(0, "В.Х * 2").unwrap();
    assert_eq!(b.text().unwrap(), text! {
        |выбрать 1 как Х поместить ВТ; // своё
        |ВЫБРАТЬ
        |  В.Х КАК Х,
        |  В.Х * 2 КАК Поле2
        |ИЗ
        |  ВТ КАК В
    });
    b.items[1].query.remove_field(1);
    assert_eq!(b.text().unwrap(), x, "back to what it was");
}
#[test]
fn remarks_that_go_are_told() {
    let mut b = read(text! {
        |ВЫБРАТЬ
        |  Т.А, // важно
        |  Т.Б
        |ИЗ
        |  ВТ КАК Т
    });
    assert!(!b.items[0].loses());
    b.items[0].query.remove_field(1);
    assert!(b.items[0].loses());
}
#[test]
fn rows_of_the_mock_up() {
    let q = read(REST).items.remove(1).query;
    let v: Vec<_> = q.rows(0).into_iter().map(|r| (r.expr, r.name, r.sum, r.test, r.order)).collect();
    let row = |e: &str, n: &str, s, t: &str, o| (e.to_string(), n.to_string(), s, t.to_string(), o);
    assert_eq!(v, [row("Т.Наименование", "Товар", None, "", Some(0)), row("О.Остаток", "Остаток", Some(Sum::Sum), "> 0", None), row("Т.Цена", "Цена", None, "", None)]);
}
#[test]
fn sums_group_other_fields() {
    let mut q = one(text! {
        |ВЫБРАТЬ
        |  Т.А КАК А,
        |  Т.Б КАК Б,
        |  &П КАК П
        |ИЗ
        |  ВТ КАК Т
    });
    let r = row(&q, "Т.Б");
    q.set_row(0, &r, &r.expr, Some(Sum::Sum)).unwrap();
    is(&q, text! {
        |ВЫБРАТЬ
        |  Т.А КАК А,
        |  СУММА(Т.Б) КАК Б,
        |  &П КАК П
        |ИЗ
        |  ВТ КАК Т
        |
        |СГРУППИРОВАТЬ ПО
        |  Т.А
    });
    q.add_field(0, "Т.В").unwrap();
    assert_eq!(q.parts[0].group, ["Т.А", "Т.В"]);
    let r = row(&q, "Т.А");
    q.set_row(0, &r, "Т.Г", None).unwrap();
    assert_eq!(q.parts[0].group, ["Т.Г", "Т.В"]);
    let r = row(&q, "Т.Б");
    q.set_row(0, &r, &r.expr, None).unwrap();
    assert!(q.parts[0].group.is_empty());
}
#[test]
fn condition_and_order_follow_the_field() {
    let mut q = one(text! {
        |ВЫБРАТЬ
        |  Т.А КАК А
        |ИЗ
        |  ВТ КАК Т
    });
    q.set_test(0, &row(&q, "Т.А"), "5").unwrap();
    q.set_way(&row(&q, "Т.А"), Some(Way::Down));
    is(&q, text! {
        |ВЫБРАТЬ
        |  Т.А КАК А
        |ИЗ
        |  ВТ КАК Т
        |ГДЕ
        |  Т.А = 5
        |
        |УПОРЯДОЧИТЬ ПО
        |  А УБЫВ
    });
    let r = row(&q, "Т.А");
    q.set_row(0, &r, "Т.Б", Some(Sum::Max)).unwrap();
    q.rename_field(0, "Больше").unwrap();
    is(&q, text! {
        |ВЫБРАТЬ
        |  МАКСИМУМ(Т.Б) КАК Больше
        |ИЗ
        |  ВТ КАК Т
        |
        |ИМЕЮЩИЕ
        |  МАКСИМУМ(Т.Б) = 5
        |
        |УПОРЯДОЧИТЬ ПО
        |  Больше УБЫВ
    });
    q.set_test(0, &row(&q, "Т.Б"), "").unwrap();
    q.set_way(&row(&q, "Т.Б"), None);
    is(&q, text! {
        |ВЫБРАТЬ
        |  МАКСИМУМ(Т.Б) КАК Больше
        |ИЗ
        |  ВТ КАК Т
    });
    assert!(q.set_test(0, &row(&q, "Т.Б"), "> 1, 2").is_err() && q.set_row(0, &row(&q, "Т.Б"), "Т.Б ИЗ Х", None).is_err());
}
#[test]
fn conditions_without_a_column_have_lines() {
    let q = one(text! {
        |ВЫБРАТЬ
        |  Т.А КАК А
        |ИЗ
        |  ВТ КАК Т
        |ГДЕ
        |  Т.Б В (&С)
        |  И НЕ Т.В
        |  И (Т.А = 1 ИЛИ Т.А = 2)
        |  И Т.Г МЕЖДУ 1 И 2
        |  И Т.А <> 7
    });
    let v: Vec<_> = q.rows(0).into_iter().map(|r| (r.expr, r.test, r.field.is_some())).collect();
    assert_eq!(v, [("Т.А", "<> 7", true), ("Т.Б", "В (&С)", false), ("НЕ Т.В", "", false), ("(Т.А = 1 ИЛИ Т.А = 2)", "", false), ("Т.Г", "МЕЖДУ 1 И 2", false)].map(|(a, b, c)| (a.to_string(), b.to_string(), c)));
}
#[test]
fn tables_and_joins() {
    let mut q = Batch::fresh().items.remove(0).query;
    let a = q.add_source(0, Table::Named { name: "Справочник.Товары".into(), params: vec![] });
    let b = q.add_source(0, Table::Temp { name: "ВТ".into() });
    let c = q.add_source(0, Table::Temp { name: "ВТ".into() });
    q.toggle(0, a, "Код");
    q.toggle(0, b, "Код");
    q.toggle(0, c, "Код");
    assert_eq!(q.names, ["Код", "Код1", "Код2"]);
    q.parts[0].link(a, b, "ВТ.Товар = Товары.Ссылка").unwrap();
    q.parts[0].link(b, a, "ВТ.Х = 1 ИЛИ ВТ.Х = 2").unwrap();
    assert_eq!((q.parts[0].links.len(), q.parts[0].links[0].kind), (1, Join::Left));
    q.parts[0].link(b, c, "ВТ.Товар = ВТ1.Товар").unwrap();
    assert!(q.parts[0].link(a, c, "1 = 1").is_err());
    q.rename_source(0, b, "Б").unwrap();
    is(&q, text! {
        |ВЫБРАТЬ
        |  Товары.Код КАК Код,
        |  Б.Код КАК Код1,
        |  ВТ1.Код КАК Код2
        |ИЗ
        |  Справочник.Товары КАК Товары
        |    ЛЕВОЕ СОЕДИНЕНИЕ ВТ КАК Б
        |      ЛЕВОЕ СОЕДИНЕНИЕ ВТ КАК ВТ1
        |      ПО (Б.Товар = ВТ1.Товар)
        |    ПО (Б.Товар = Товары.Ссылка
        |    И (Б.Х = 1 ИЛИ Б.Х = 2))
    });
    assert_eq!(one(&q.text().unwrap()).text().unwrap(), q.text().unwrap());
    assert_eq!(q.parts[0].used(b), ["Код", "Товар", "Х"]);
    q.remove_source(0, b);
    is(&q, text! {
        |ВЫБРАТЬ
        |  Товары.Код КАК Код,
        |  ВТ1.Код КАК Код2
        |ИЗ
        |  Справочник.Товары КАК Товары,
        |  ВТ КАК ВТ1
    });
    q.toggle(0, a, "Код");
    assert_eq!(q.names, ["Код2"]);
}
#[test]
fn parts_of_a_union_keep_their_columns() {
    let mut q = one(text! {
        |ВЫБРАТЬ
        |  Т.А КАК А
        |ИЗ
        |  ВТ КАК Т
    });
    let p = q.add_part();
    let s = q.add_source(p, Table::Temp { name: "Д".into() });
    q.toggle(p, s, "Б");
    let r = &q.rows(p)[0];
    let r = r.clone();
    q.set_row(p, &r, "Д.А", None).unwrap();
    is(&q, text! {
        |ВЫБРАТЬ
        |  Т.А КАК А,
        |  NULL КАК Б
        |ИЗ
        |  ВТ КАК Т
        |
        |ОБЪЕДИНИТЬ ВСЕ
        |
        |ВЫБРАТЬ
        |  Д.А,
        |  Д.Б
        |ИЗ
        |  Д КАК Д
    });
    q.move_field(1, 0);
    assert_eq!((&q.names[0], &q.parts[1].fields[0]), (&"Б".to_string(), &"Д.Б".to_string()));
    q.toggle(p, s, "Б");
    assert_eq!(q.names, ["А"]);
    q.remove_part(0);
    is(&q, text! {
        |ВЫБРАТЬ
        |  Д.А КАК А
        |ИЗ
        |  Д КАК Д
    });
}
#[test]
fn small_texts() {
    assert_eq!(parted("СУММА(О.Остаток) > 0"), Some(("СУММА(О.Остаток)".into(), "> 0".into())));
    assert_eq!(parted("А = 1 ИЛИ Б = 2"), None);
    assert_eq!(parted("А.Х НЕ В (1)"), Some(("А.Х".into(), "НЕ В (1)".into())));
    assert_eq!(Sum::read("КОЛИЧЕСТВО(РАЗЛИЧНЫЕ А.Х)"), Some((Sum::Distinct, "А.Х".into())));
    assert_eq!(Sum::read("СУММА(А) + СУММА(Б)"), None);
    assert_eq!((test_of("&П"), test_of(">= 2"), test_of("В (1)")), ("= &П".into(), ">= 2".into(), "В (1)".into()));
    assert_eq!(params("А = &П И Б = &П ИЛИ В = &Р + \"&нет\""), ["П", "Р"]);
    assert_eq!(list("А.Х, СУММА(1, 2)").unwrap(), ["А.Х", "СУММА(1, 2)"]);
}
#[test]
fn maker_of_a_temporary_table() {
    let b = read("ВЫБРАТЬ 1 КАК Х ПОМЕСТИТЬ ВТ; ВЫБРАТЬ 1 ИЗ ВТ КАК ВТ; УНИЧТОЖИТЬ ВТ; ВЫБРАТЬ 2 ИЗ ВТ КАК ВТ");
    assert_eq!((b.maker(1, "вт"), b.maker(3, "ВТ"), b.maker(1, "Другая")), (Some(0), None, None));
}

/// How much of real code is read; `REGISTR_BSL` names a folder with modules.
#[test]
#[ignore]
fn real_modules() {
    fn walk(d: &std::path::Path, f: &mut dyn FnMut(&str)) { for e in std::fs::read_dir(d).unwrap().flatten() { let p = e.path(); if p.is_dir() { walk(&p, f) } else if p.extension().is_some_and(|e| e == "bsl") { f(&std::fs::read_to_string(&p).unwrap_or_default()) } } }
    let (mut all, mut why, mut worst, mut whole) = (0, std::collections::BTreeMap::<String, (usize, String)>::new(), std::time::Duration::ZERO, std::time::Duration::ZERO);
    walk(std::path::Path::new(&std::env::var("REGISTR_BSL").unwrap()), &mut |m| for t in registr::lexer::lex(m, false).unwrap_or_default() {
        let registr::lexer::Tok::Str(x) = &t.tok else { continue };
        if !x.trim_start().to_uppercase().starts_with("ВЫБРАТЬ") { continue }
        all += 1;
        let at = std::time::Instant::now();
        let r = Batch::read(x);
        whole += at.elapsed();
        worst = worst.max(at.elapsed());
        match r { Ok(b) => { assert_eq!(b.text().unwrap(), **x); for i in &b.items { let mut i = i.clone(); i.query.allowed = !i.query.allowed; let t = i.text().unwrap(); Batch::read(&t).map(|_| ()).unwrap_or_else(|e| panic!("{e}\n{t}")); } } Err(e) => { let k: String = e.split(['«', ':']).next().unwrap().into(); let w = why.entry(k).or_insert((0, format!("{e}\n{x}"))); w.0 += 1; } }
    });
    println!("queries {all}, refused {}, read {whole:?}, the longest {worst:?}", why.values().map(|w| w.0).sum::<usize>());
    for (k, (n, x)) in &why { println!("---- {n} {k}\n{}", x.chars().take(900).collect::<String>()) }
}

#[test]
fn a_query_is_tried_on_a_base() {
    use registr::interp::Interp;
    use registr::query_try::{Ask, Tried, run};
    use registr::value::Value;
    let dir = std::env::temp_dir().join(format!("registr-try-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let base = dir.join("base.db").to_string_lossy().into_owned();
    let cfg = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo");
    let load = std::sync::Arc::new(registr::meta::load(&cfg).unwrap());
    let ask = |text: &str, values: &[(&str, &str)]| -> Result<Tried, String> { run(&Ask { cfg: load.clone(), base: base.clone(), text: text.into(), values: values.iter().map(|(n, v)| (n.to_string(), v.to_string())).collect() }, |_| {}) };

    // a base is not made by a look at it
    assert!(ask("ВЫБРАТЬ 1 КАК Ч", &[]).unwrap_err().contains("F5") && !std::path::Path::new(&base).exists());
    let i = Interp::open(&cfg, &base).unwrap();
    let goods = load.objects.iter().position(|o| o.name == "Товары").unwrap();
    for n in ["Лампа", "Кабель", "Стол"] { let o = i.create_object(goods).unwrap(); i.set(&o, "наименование", Value::Str(n.into())).unwrap(); i.call_method(&o, "Записать", vec![]).unwrap(); }
    drop(i);

    let all = "ВЫБРАТЬ Т.Ссылка КАК Товар, 2 + 2 КАК Ч ПОМЕСТИТЬ ВТ ИЗ Справочник.Товары КАК Т ГДЕ Т.Ссылка В (&Товары) ; ВЫБРАТЬ В.Товар КАК Товар, В.Ч КАК Ч ИЗ ВТ КАК В УПОРЯДОЧИТЬ ПО В.Товар.Наименование";
    let t = ask(all, &[("Товары", "Стол; Лампа")]).unwrap();
    assert_eq!((t.rows.clone(), t.cols[0].number, t.cols[1].number, t.more), (vec![vec!["Лампа".to_string(), "4".into()], vec!["Стол".into(), "4".into()]], false, true, false));
    assert!(ask(all, &[("Товары", "Шкаф")]).unwrap_err().contains("Шкаф"));
    assert_eq!(ask("ВЫБРАТЬ Т.Наименование ИЗ Справочник.Товары КАК Т ГДЕ Т.Ссылка = &Т", &[("Т", "Кабель")]).unwrap().index, Some(true));
    assert_eq!(ask("ВЫБРАТЬ Т.Наименование ИЗ Справочник.Товары КАК Т", &[]).unwrap().index, Some(false));
    let _ = std::fs::remove_dir_all(&dir);
}
#[test]
fn the_checker_knows_fields_of_tables() {
    let cfg = registr::meta::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo")).unwrap();
    let mut c = registr::query_check::Checker::new(&cfg);
    let names = |c: &mut registr::query_check::Checker, t: &str| c.fields(t).map(|f| f.into_iter().map(|f| f.0).collect::<Vec<_>>()).unwrap_or_default();
    assert!(names(&mut c, "РегистрНакопления.ОстаткиТоваров.Остатки").contains(&"КоличествоОстаток".into()));
    assert!(names(&mut c, "Документ.Реализация.Товары").contains(&"НомерСтроки".into()));
    assert!(names(&mut c, "Документ.Нет").is_empty());
    assert_eq!(c.text("ВЫБРАТЬ Т.Нету КАК Н ИЗ Справочник.Товары КАК Т").len(), 1);
}
#[test]
fn temporary_tables_are_found_everywhere() {
    let q = one("ВЫБРАТЬ А.Х ИЗ А КАК А ЛЕВОЕ СОЕДИНЕНИЕ РегистрНакопления.Р.Остатки(, Т В (ВЫБРАТЬ Б.Т ИЗ Б КАК Б)) КАК О ПО А.Х = О.Т ГДЕ А.Х В (ВЫБРАТЬ В.Х ИЗ (ВЫБРАТЬ Г.Х КАК Х ИЗ Г КАК Г) КАК В)");
    let mut v = q.temps();
    v.sort();
    assert_eq!(v, ["А", "Б", "Г"]);
}
