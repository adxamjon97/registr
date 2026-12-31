//! «Настроить список…»: the filter, the order, the groups and the colours of lists of the window and of dynamic lists of forms.
use andoza::bsl_text;
use registr::feed::{Cond, Feed, Heads, IN_SPAN, Paint, Row, Setup, Sort, View};
use registr::form::{What, form};
use registr::interp::Interp;
use registr::objects::Obj;
use registr::report::{Span, Unit};
use registr::value::{Value, parse_date};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

const CODE: &str = bsl_text!(
    r#"
    |
    |Процедура ДляСписка(Сколько = 250) Экспорт
    |  НачатьТранзакцию();
    |  Кто = Новый Массив;
    |  Для Н = 1 По 5 Цикл К = Справочники.Контрагенты.СоздатьЭлемент(); К.Наименование = "Клиент " + (9 - Н); К.Записать(); Кто.Добавить(К.Ссылка); КонецЦикла;
    |  Кто.Добавить(Справочники.Контрагенты.ПустаяСсылка());
    |  Для Н = 1 По Сколько Цикл
    |    Д = Документы.Оплата.СоздатьДокумент(); Д.Дата = '20260101' + Цел(Н / 3) * 40000; Д.Контрагент = Кто[Н % 6]; Д.Сумма = (Н * 37) % 100 + 0.5; Д.Записать();
    |  КонецЦикла;
    |  ЗафиксироватьТранзакцию();
    |КонецПроцедуры
    |
    "#
);
struct Folder(PathBuf);
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(from: &Path, to: &Path) { std::fs::create_dir_all(to).unwrap(); for e in std::fs::read_dir(from).unwrap().flatten() { let t = to.join(e.file_name()); if e.path().is_dir() { copy(&e.path(), &t) } else { std::fs::copy(e.path(), t).unwrap(); } } }
/// A copy of a configuration with a base in memory, or with `REGISTR_PG=postgres://…` in a new schema.
fn made(name: &str, from: &str, change: impl Fn(&Path)) -> (Folder, Interp) {
    let d = Folder(std::env::temp_dir().join(format!("registr-setup-{name}-{}", std::process::id())));
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join(from), &d.0);
    change(&d.0);
    #[allow(unused_mut)]
    let mut address = ":memory:".to_string();
    #[cfg(feature = "postgres")]
    if let Ok(url) = std::env::var("REGISTR_PG") {
        let s = format!("setup_{name}_{}", std::process::id());
        postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
        address = format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" });
    }
    let i = Interp::open(&d.0, &address).unwrap();
    (d, i)
}
fn add(p: &Path, text: &str) { std::fs::write(p, std::fs::read_to_string(p).unwrap() + text).unwrap() }
fn base(name: &str, count: i64) -> (Folder, Interp) {
    let b = made(name, "examples/savdo", |d| add(&d.join("CommonModules/Торговля/Ext/Module.bsl"), CODE));
    b.1.call_export("Торговля.ДляСписка", vec![Value::int(count)]).unwrap();
    b
}
fn payments(i: &Interp) -> Feed { Feed::open(i, i.cfg.objects.iter().position(|o| o.name == "Оплата").unwrap()).unwrap() }
fn is(path: &str, how: &str, value: Value) -> Cond { Cond { how: how.into(), value, ..Cond::new(path) } }
fn by(path: &str, down: bool) -> Sort { Sort { path: path.into(), down } }
fn day(t: &str) -> i64 { parse_date(t).unwrap() }
/// The cells of a column from the first row to the last; the place of a row is where it is.
fn cells(i: &Interp, f: &Feed, col: &str) -> Vec<String> {
    let c = f.fields.iter().position(|x| x.name == col).unwrap();
    (0..f.count).map(|k| { let (p, n) = f.line(i, k).unwrap().unwrap(); if k % 9 == 0 { assert_eq!(f.place(i, p[n].id).unwrap(), Some(k), "{col} {k}") } p[n].cells[c].clone() }).collect()
}
/// Each heading stands over rows with its value and over all of them.
fn suits(h: &Heads, level: usize, cells: &[String]) {
    let all: Vec<_> = h.all.iter().filter(|h| h.level == level).collect();
    assert_eq!(all.iter().map(|h| h.count).sum::<usize>(), cells.len());
    for h in all { for c in &cells[h.from..h.from + h.count] { assert!(*c == h.text || c.is_empty() && h.text == "пусто" || c.starts_with(&h.text), "{c} under {}", h.text) } }
}

#[test]
fn a_condition_goes_through_a_reference() {
    let (_d, i) = base("dot", 250);
    let mut f = payments(&i);
    f.settle(&i, Setup { filter: vec![is("Контрагент.Наименование", "НачинаетсяС", Value::str("Клиент 8"))], ..Default::default() }).unwrap();
    assert!(f.count > 30 && cells(&i, &f, "Контрагент").iter().all(|c| c == "Клиент 8"));
    assert_eq!(f.others(&i), [(0, "Контрагент.Наименование".to_string(), "начинается с Клиент 8".to_string())]);
}
#[test]
fn a_kind_of_comparison_leaves_its_rows() {
    let (_d, i) = base("kinds", 250);
    let mut f = payments(&i);
    let who: Vec<Value> = { let (p, n) = f.line(&i, 0).unwrap().unwrap(); let k = f.fields.iter().position(|x| x.name == "Контрагент").unwrap(); vec![p[n].values[k].clone(), p[n + 1].values[k].clone()] };
    let all = Value::obj(Obj::Array(std::cell::RefCell::new(who)));
    let mut count = |c: Cond| { f.settle(&i, Setup { filter: vec![c], ..Default::default() }).unwrap(); f.count };
    let n = Value::int;
    assert_eq!(count(is("Сумма", "Больше", n(50))) + count(is("Сумма", "МеньшеИлиРавно", n(50))), 250);
    assert_eq!(count(is("Контрагент", "ВСписке", all.clone())) + count(is("Контрагент", "НеВСписке", all)), 250);
    assert_eq!(count(is("Контрагент", "Заполнено", Value::Undefined)) + count(is("Контрагент", "НеЗаполнено", Value::Undefined)), 250);
    // a day is the whole day
    let d = Value::Date(day("20260103"));
    let (on, off) = (count(is("Дата", "Равно", d.clone())), count(is("Дата", "НеРавно", d.clone())));
    assert_eq!((on > 0, on + off), (true, 250));
    assert_eq!(count(is("Дата", "Больше", d.clone())) + count(is("Дата", "МеньшеИлиРавно", d.clone())), 250);
    assert_eq!(count(is("Дата", "БольшеИлиРавно", d.clone())) - count(is("Дата", "Больше", d)), on);
}
#[test]
fn what_is_off_or_has_no_value_leaves_all_rows() {
    let (_d, i) = base("off", 40);
    let mut f = payments(&i);
    f.settle(&i, Setup { filter: vec![Cond { on: false, ..is("Сумма", "Больше", Value::int(50)) }, Cond::new("Контрагент")], ..Default::default() }).unwrap();
    assert_eq!((f.count, f.narrowed(), f.settings(&i, None).now.filter.len()), (40, false, 2));
}
#[test]
fn the_strip_takes_what_it_can_show() {
    let (_d, i) = base("strip", 250);
    let mut f = payments(&i);
    let s = Span::of(Unit::Month, day("20260201"));
    let set = Setup { filter: vec![Cond { how: IN_SPAN.into(), span: Some(s), ..Cond::new("Дата") }, is("Проведен", "Равно", Value::Bool(false)), is("Сумма", "Равно", Value::Num("37.5".parse().unwrap())), is("Сумма", "Меньше", Value::int(90))], ..Default::default() };
    let span = f.settle(&i, set.clone()).unwrap();
    assert_eq!((span, f.ask.posted, f.ask.only.len(), f.ask.more.len()), (Some(s), Some(false), 1, 1));
    assert_eq!(f.settings(&i, span).now.filter, set.filter);
}
#[test]
fn rows_go_by_several_fields() {
    let (_d, i) = base("order", 250);
    let mut f = payments(&i);
    f.settle(&i, Setup { order: vec![by("Контрагент.Наименование", true), by("Сумма", false)], ..Default::default() }).unwrap();
    let v: Vec<(String, f64)> = cells(&i, &f, "Контрагент").into_iter().zip(cells(&i, &f, "Сумма").iter().map(|t| t.replace(',', ".").replace('\u{a0}', "").parse().unwrap())).collect();
    assert!(v.windows(2).all(|w| w[0].0 > w[1].0 || w[0].0 == w[1].0 && w[0].1 <= w[1].1), "{v:?}");
    // one column is what its heading shows
    f.settle(&i, Setup { order: vec![by("Сумма", true)], ..Default::default() }).unwrap();
    assert_eq!((f.fields[f.ask.sort.0].name.as_str(), f.ask.sort.1, f.ask.order.len()), ("Сумма", true, 0));
}
#[test]
fn groups_stand_over_their_rows() {
    let (_d, i) = base("groups", 250);
    let mut f = payments(&i);
    for filter in [vec![], vec![is("Сумма", "Больше", Value::int(20))]] {
        f.settle(&i, Setup { filter, groups: vec!["Контрагент".into(), "Дата".into()], order: vec![by("Дата", true)], ..Default::default() }).unwrap();
        let h = f.heads(&i).unwrap().unwrap();
        assert_eq!((h.deep, h.all.iter().filter(|h| h.level == 0).count(), &*h.all[0].text), (2, 6, "пусто"));
        suits(&h, 0, &cells(&i, &f, "Контрагент"));
        suits(&h, 1, &cells(&i, &f, "Дата"));
        // days go down as the order asks
        let days: Vec<&str> = h.all[1..].iter().take_while(|h| h.level == 1).map(|h| &*h.text).collect();
        assert!(days.len() > 3 && days.windows(2).all(|w| (&w[0][3..5], &w[0][..2]) > (&w[1][3..5], &w[1][..2])), "{days:?}");
        let v = View::new(&h, &HashSet::new());
        assert_eq!((v.len(), v.at(2), v.place(0)), (f.count + h.all.len(), Some(Row::Data(0)), Some(2)));
    }
}
#[test]
fn groups_by_a_flag_and_a_number() {
    let (_d, i) = base("flags", 90);
    let mut f = payments(&i);
    f.settle(&i, Setup { groups: vec!["Проведен".into(), "Сумма".into()], ..Default::default() }).unwrap();
    let h = f.heads(&i).unwrap().unwrap();
    assert_eq!((h.all[0].text.as_str(), h.all[0].count), ("Нет", 90));
    suits(&h, 1, &cells(&i, &f, "Сумма"));
}
#[test]
fn colours_come_with_the_rows() {
    let (_d, i) = base("paint", 250);
    let mut f = payments(&i);
    let paints = vec![Paint { back: false, tone: 0, cond: is("Сумма", "Больше", Value::int(50)) }, Paint { back: true, tone: 1, cond: is("Контрагент.Наименование", "Содержит", Value::str("8")) }, Paint { back: true, tone: 2, cond: Cond::new("Контрагент") }];
    f.settle(&i, Setup { paints, ..Default::default() }).unwrap();
    let (s, k) = (cells(&i, &f, "Сумма"), cells(&i, &f, "Контрагент"));
    for r in 0..f.count {
        let (p, n) = f.line(&i, r).unwrap().unwrap();
        let wish: Vec<usize> = [s[r].replace(',', ".").parse::<f64>().unwrap() > 50.0, k[r].contains('8')].iter().enumerate().filter(|x| *x.1).map(|x| x.0).collect();
        assert_eq!(p[n].paints, wish, "{} {}", s[r], k[r]);
    }
}
#[test]
fn a_list_comes_back_as_it_was_set() {
    let (_d, i) = base("kept", 120);
    let mut f = payments(&i);
    let s = Setup { filter: vec![is("Сумма", "Больше", Value::int(20)), Cond { on: false, ..is("Контрагент.Наименование", "Содержит", Value::str("8")) }], order: vec![by("Контрагент", false), by("Сумма", true)], groups: vec!["Контрагент".into()], paints: vec![Paint { back: true, tone: 1, cond: is("Дата", "Больше", Value::Date(day("20260105"))) }] };
    let span = f.settle(&i, s.clone()).unwrap();
    f.keep(&i, span).unwrap();
    let mut g = payments(&i);
    assert!(g.recall(&i).0);
    g.read(&i).unwrap();
    assert_eq!((g.settings(&i, None).now, g.count), (s, f.count));
    // the first state is what the configuration gives
    let first = g.settings(&i, None).start;
    assert_eq!(first, Setup { order: vec![by("Дата", true)], ..Default::default() });
    g.settle(&i, first).unwrap();
    g.keep(&i, None).unwrap();
    assert_eq!((g.count, payments(&i).recall(&i).0), (120, false));
}
#[test]
fn what_the_configuration_has_no_more_is_left_out() {
    let (_d, i) = base("gone", 30);
    let mut f = payments(&i);
    f.settle(&i, Setup { filter: vec![is("НетТакого", "Равно", Value::int(1)), is("Сумма", "ВИерархии", Value::int(1))], order: vec![by("Контрагент.НетТакого", true)], groups: vec!["НетТакого".into()], paints: vec![] }).unwrap();
    assert_eq!((f.count, f.settings(&i, None).now), (30, f.settings(&i, None).start));
}

// ---- lists of forms
fn orders(name: &str, change: impl Fn(&Path)) -> (Folder, Interp) { let b = made(name, "tests/forms", change); b.1.call_export("Начало.Заполнить", vec![]).unwrap(); b }
struct Shown { f: Rc<Obj>, t: usize }
impl Shown {
    fn new(i: &Interp) -> Shown { let f = i.create_form("Документ.Заказ.ФормаСписка", &Value::Undefined).unwrap().unwrap(); i.show_form(&f).unwrap(); let t = form(&f).items.borrow().iter().position(|x| x.what == What::Table).unwrap(); i.count_rows(&f, t).unwrap(); Shown { f, t } }
    fn all(&self, i: &Interp, item: &str) -> Vec<String> { let n = i.count_rows(&self.f, self.t).unwrap(); let k = form(&self.f).items.borrow().iter().position(|x| x.name == item).unwrap(); (0..n).map(|r| i.show_text(&self.f, k, Some(r))).collect() }
    fn settle(&self, i: &Interp, s: Setup) { let may = i.list_bars(&self.f, self.t, &["номер", "дата", "клиент", "срочный", "суммадокумента"].map(String::from)).unwrap(); i.settle_list(&self.f, self.t, s, &may).unwrap() }
}
#[test]
fn a_list_of_a_form_is_set_the_same_way() {
    let (_d, i) = orders("form", |_| {});
    let x = Shown::new(&i);
    let (names, n) = (x.all(&i, "СписокКлиент"), x.all(&i, "СписокНомер").len());
    let who = names[0].clone();
    let s = Setup { filter: vec![is("Клиент.Наименование", "Содержит", Value::str(&who))], order: vec![by("Клиент", false), by("Номер", true)], groups: vec!["Клиент".into()], paints: vec![Paint { back: false, tone: 0, cond: is("Клиент.Код", "Заполнено", Value::Undefined) }] };
    x.settle(&i, s.clone());
    let left = x.all(&i, "СписокКлиент");
    assert!(!left.is_empty() && left.len() < n && left.iter().all(|c| *c == who), "{left:?}");
    assert_eq!(i.list_settings(&x.f, x.t).unwrap().now, s);
    assert_eq!((i.list_others(&x.f, x.t).len(), i.list_paints(&x.f, x.t, 0)), (1, vec![0]));
    assert_eq!(i.list_heads(&x.f, x.t).unwrap().unwrap().all.iter().map(|h| (h.text.clone(), h.count)).collect::<Vec<_>>(), [(who, left.len())]);
    // another window of the same user has the same list
    let y = Shown::new(&i);
    let may = i.list_bars(&y.f, y.t, &[]).unwrap();
    i.recall_list_bar(&y.f, y.t, &may);
    assert_eq!((i.list_settings(&y.f, y.t).unwrap().now, y.all(&i, "СписокНомер")), (s, x.all(&i, "СписокНомер")));
    // and back to what the configuration gives
    i.command(&y.f, "Form.Item.Список.StandardCommand.DynamicListStandardSettings").unwrap();
    assert_eq!(y.all(&i, "СписокНомер").len(), n);
}
#[test]
fn groups_of_a_form_stand_over_their_rows() {
    let (_d, i) = orders("heads", |_| {});
    let x = Shown::new(&i);
    x.settle(&i, Setup { groups: vec!["Клиент".into(), "Дата".into()], ..Default::default() });
    let h = i.list_heads(&x.f, x.t).unwrap().unwrap();
    suits(&h, 0, &x.all(&i, "СписокКлиент"));
    suits(&h, 1, &x.all(&i, "СписокДата"));
}
#[test]
fn a_filter_of_the_module_stays() {
    let (_d, i) = orders("module", |_| {});
    let x = Shown::new(&i);
    let all = x.all(&i, "СписокНомер").len();
    let k = form(&x.f).items.borrow().iter().position(|x| x.name == "ТолькоСрочные").unwrap();
    i.enter(&x.f, k, None, Value::Bool(true)).unwrap();
    let urgent = x.all(&i, "СписокНомер").len();
    let s = i.list_settings(&x.f, x.t).unwrap();
    assert_eq!((urgent < all, s.now.filter.len(), s.fixed), (true, 0, vec!["Срочный: Да".to_string()]));
    x.settle(&i, Setup { filter: vec![is("СуммаДокумента", "Больше", Value::int(-1))], ..s.start });
    assert_eq!((x.all(&i, "СписокНомер").len(), i.list_settings(&x.f, x.t).unwrap().fixed.len()), (urgent, 1));
}
#[test]
fn a_press_on_a_heading_and_the_window_have_one_order() {
    let (_d, i) = orders("press", |_| {});
    let x = Shown::new(&i);
    let k = form(&x.f).items.borrow().iter().position(|x| x.name == "СписокКлиент");
    form(&x.f).current.set(k);
    i.command(&x.f, "Form.Item.Список.StandardCommand.SortListDesc").unwrap();
    assert_eq!((i.list_settings(&x.f, x.t).unwrap().now.order, i.list_sorted(&x.f, x.t)), (vec![by("Клиент", true)], Some(("клиент".into(), true))));
}
#[test]
fn a_module_may_forbid_a_field() {
    let (_d, i) = orders("ban", |d| add(&d.join("Documents/Заказ/Forms/ФормаСписка/Ext/Form/Module.bsl"), bsl_text! {
        |
        |&НаСервере
        |Процедура Запретить() Экспорт
        |П = Новый Массив; П.Добавить("Клиент"); Список.УстановитьОграниченияИспользованияВГруппировке(П);
        |КонецПроцедуры
        |
    }));
    let x = Shown::new(&i);
    i.call_method(&Value::Obj(x.f.clone()), "Запретить", vec![]).unwrap();
    let no: HashMap<String, [bool; 3]> = i.list_settings(&x.f, x.t).unwrap().fields.into_iter().map(|a| (a.path, a.no)).collect();
    assert_eq!((no["Клиент"], no["Дата"]), ([false, false, true], [false; 3]));
}
/// `REGISTR_BIG=1000000 cargo test --release --test list_setup long -- --ignored --nocapture`
#[test]
#[ignore]
fn a_long_list_in_groups() {
    let n: i64 = std::env::var("REGISTR_BIG").ok().and_then(|n| n.parse().ok()).unwrap_or(200_000);
    let (_d, i) = base("big", n);
    let t = |what: &str, f: &mut dyn FnMut()| { let t = std::time::Instant::now(); f(); println!("{what}: {:?}", t.elapsed()) };
    let mut f = payments(&i);
    let sum = is("Сумма", "Больше", Value::int(50));
    t("group by a reference", &mut || { f.settle(&i, Setup { groups: vec!["Контрагент".into()], ..Default::default() }).unwrap(); });
    t("its headings", &mut || { f.heads(&i).unwrap().unwrap(); });
    t("a page from the middle", &mut || { f.line(&i, f.count / 2).unwrap(); });
    t("another page", &mut || { f.line(&i, f.count / 3).unwrap(); });
    t("group by a day", &mut || { f.settle(&i, Setup { groups: vec!["Дата".into()], ..Default::default() }).unwrap(); });
    t("its headings", &mut || { println!("{:?}", f.heads(&i).unwrap().map(|h| h.all.len())); });
    t("a page from the middle", &mut || { f.line(&i, f.count / 2).unwrap(); });
    t("colours only", &mut || { f.settle(&i, Setup { paints: vec![Paint { back: true, tone: 0, cond: sum.clone() }], ..Default::default() }).unwrap(); });
    t("a page with colours", &mut || { f.line(&i, f.count / 2).unwrap(); });
    t("a page after it", &mut || { f.line(&i, f.count / 2 + 100).unwrap(); });
    t("a filter", &mut || { f.settle(&i, Setup { filter: vec![sum.clone()], ..Default::default() }).unwrap(); });
}
