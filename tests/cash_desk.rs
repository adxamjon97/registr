//! The cash desk of `examples/savdo`: groups, cards of goods, a receipt, one press to pay.
use andoza::bsl_text;
use registr::form::form;
use registr::interp::Interp;
use registr::objects::Obj;
use registr::ui;
use registr::value::Value;
use std::path::{Path, PathBuf};
use std::rc::Rc;


fn asked(i: &Interp, query: &str) -> Vec<String> { ui::query(i, query).unwrap().rows.iter().map(|row| row.iter().map(|value| ui::show(i, value).replace('\u{a0}', "")).collect::<Vec<_>>().join("|")).collect() }
fn item(desk: &Rc<Obj>, name: &str) -> usize { form(desk).items.borrow().iter().position(|item| item.name == name).unwrap_or_else(|| panic!("no element {name}")) }
fn column(i: &Interp, desk: &Rc<Obj>, table: &str, name: &str) -> Vec<String> { (0..i.count_rows(desk, item(desk, table)).unwrap()).map(|row| i.show_text(desk, item(desk, name), Some(row)).replace('\u{a0}', "")).collect() }
fn choose(i: &Interp, desk: &Rc<Obj>, table: &str, row: usize) {
    i.stand(desk, item(desk, table), Some(row)).unwrap();
    i.choose_row(desk, item(desk, table), None).unwrap();
}
fn said(i: &Interp) -> String { i.messages.borrow_mut().drain(..).chain(i.notices.borrow_mut().drain(..)).collect::<Vec<_>>().join("\n") }

/// Three groups of goods, ten of each in stock. Milk has a photograph of one point.
const FILL: &str = bsl_text! {
    |Процедура Наполнить() Экспорт
    |  Склад              = Справочники.Склады.СоздатьЭлемент();
    |  Склад.Наименование = "Магазин";
    |  Склад.Записать();
    |  Поставщик              = Справочники.Контрагенты.СоздатьЭлемент();
    |  Поставщик.Наименование = "Поставщик";
    |  Поставщик.Записать();
    |  Приход            = Документы.Поступление.СоздатьДокумент();
    |  Приход.Дата       = ТекущаяДата() - 60;
    |  Приход.Склад      = Склад.Ссылка;
    |  Приход.Контрагент = Поставщик.Ссылка;
    |  Добавить("Чай", "Чай чёрный, 100 г", 13000, "4600000000017", Приход);
    |  Добавить("Чай", "Чай зелёный, 100 г", 14000, "", Приход);
    |  Добавить("Хлеб", "Хлеб белый", 4000, "", Приход);
    |  Добавить("Хлеб", "Булка", 3500, "", Приход);
    |  Добавить("Молоко", "Молоко, 1 л", 12000, "", Приход);
    |  Приход.Записать(РежимЗаписиДокумента.Проведение);
    |КонецПроцедуры
    |
    |Процедура Добавить(ИмяГруппы, Название, Цена, Штрихкод, Приход)
    |  Группа = Справочники.Товары.НайтиПоНаименованию(ИмяГруппы, Истина);
    |  Если Группа.Пустая() Тогда
    |    НоваяГруппа              = Справочники.Товары.СоздатьГруппу();
    |    НоваяГруппа.Наименование = ИмяГруппы;
    |    НоваяГруппа.Записать();
    |    Группа = НоваяГруппа.Ссылка;
    |  КонецЕсли;
    |  Товар              = Справочники.Товары.СоздатьЭлемент();
    |  Товар.Наименование = Название;
    |  Товар.Родитель     = Группа;
    |  Товар.Цена         = Цена;
    |  Товар.Штрихкод     = Штрихкод;
    |  Если ИмяГруппы = "Молоко" Тогда
    |    Товар.Фото = Новый ХранилищеЗначения(Base64Значение("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="));
    |  КонецЕсли;
    |  Товар.Записать();
    |  СтрокаПрихода            = Приход.Товары.Добавить();
    |  СтрокаПрихода.Товар      = Товар.Ссылка;
    |  СтрокаПрихода.Количество = 10;
    |  СтрокаПрихода.Цена       = Цена / 2;
    |  СтрокаПрихода.Сумма      = Цена * 5;
    |КонецПроцедуры
    |
};
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for file in std::fs::read_dir(from).unwrap().flatten() {
        let place = to.join(file.file_name());
        if file.path().is_dir() { copy(&file.path(), &place) } else { std::fs::copy(file.path(), place).unwrap(); }
    }
}
struct Shop { i: Interp, folder: PathBuf }
impl Drop for Shop { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.folder); } }
impl std::ops::Deref for Shop { type Target = Interp; fn deref(&self) -> &Interp { &self.i } }
fn shop(base: &str, name: &str) -> Shop {
    let folder = std::env::temp_dir().join(format!("registr-cash-{name}-{}", std::process::id()));
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo"), &folder);
    let modules = folder.join("CommonModules");
    let of_trade = std::fs::read_to_string(modules.join("Торговля.xml")).unwrap();
    std::fs::write(modules.join("Проба.xml"), of_trade.replace("Торговля", "Проба")).unwrap();
    std::fs::create_dir_all(modules.join("Проба/Ext")).unwrap();
    std::fs::write(modules.join("Проба/Ext/Module.bsl"), FILL).unwrap();
    let whole = folder.join("Configuration.xml");
    let text = std::fs::read_to_string(&whole).unwrap();
    std::fs::write(&whole, text.replace("<CommonModule>Торговля</CommonModule>", "<CommonModule>Торговля</CommonModule><CommonModule>Проба</CommonModule>")).unwrap();
    let i = Interp::open(&folder, base).unwrap();
    i.call_export("Проба.Наполнить", vec![]).unwrap_or_else(|error| panic!("{error}"));
    Shop { i, folder }
}
fn desk(i: &Interp) -> Rc<Obj> {
    let desk = i.create_form("ОбщаяФорма.Касса", &Value::Undefined).unwrap().unwrap();
    i.show_form(&desk).unwrap();
    desk
}

#[test]
fn groups_and_search_choose_the_cards() {
    // a base to look at with one's own eyes: KASSA=<file>
    let base = std::env::var("KASSA").unwrap_or_else(|_| ":memory:".into());
    let i = shop(&base, "cards");
    let desk = desk(&i);
    assert_eq!(column(&i, &desk, "Группы", "ГруппыНазвание"), ["Все", "Молоко", "Хлеб", "Чай"], "all groups by name");
    assert_eq!(column(&i, &desk, "Витрина", "ВитринаНазвание").len(), 5, "all goods at first");
    choose(&i, &desk, "Группы", 2);
    assert_eq!(column(&i, &desk, "Витрина", "ВитринаНазвание"), ["Булка", "Хлеб белый"], "goods of one group");
    choose(&i, &desk, "Группы", 0);
    i.enter(&desk, item(&desk, "Поиск"), None, Value::Str("чай".into())).unwrap();
    assert_eq!(column(&i, &desk, "Витрина", "ВитринаНазвание").len(), 2, "a part of a name in any case");
    let milk = |row: &Vec<String>| row.iter().filter(|photo| !photo.is_empty()).count();
    i.enter(&desk, item(&desk, "Поиск"), None, Value::Str("".into())).unwrap();
    assert_eq!(milk(&column(&i, &desk, "Витрина", "ВитринаФото")), 1, "one good has a photograph");
}

#[test]
fn a_receipt_is_paid_with_one_press() {
    let i = shop(":memory:", "paid");
    let desk = desk(&i);
    choose(&i, &desk, "Витрина", 0);
    choose(&i, &desk, "Витрина", 0);
    choose(&i, &desk, "Витрина", 1);
    assert_eq!(column(&i, &desk, "Чек", "ЧекСколько"), ["2", "1"], "the second press adds one more");
    assert_eq!(column(&i, &desk, "Витрина", "ВитринаВЧеке")[..2], ["2", "1"], "cards say how many are in the receipt");
    i.stand(&desk, item(&desk, "Чек"), Some(1)).unwrap();
    i.press(&desk, item(&desk, "ЧекМеньше")).unwrap();
    assert_eq!(column(&i, &desk, "Чек", "ЧекСумма"), ["7000"], "the last one takes the row away");
    // the scanner
    i.enter(&desk, item(&desk, "Поиск"), None, Value::Str("4600000000017".into())).unwrap();
    assert_eq!(column(&i, &desk, "Чек", "ЧекНазвание"), ["Булка", "Чай чёрный, 100 г"], "a barcode puts a good into the receipt");
    assert_eq!(i.title_of(&desk, item(&desk, "Оплатить")).replace('\u{a0}', " "), "Оплатить 20 000", "the button says the sum");

    i.press(&desk, item(&desk, "Оплатить")).unwrap();
    assert_eq!(said(&i), "Чек оплачен: 000000001", "the cashier is told");
    assert_eq!(i.count_rows(&desk, item(&desk, "Чек")).unwrap(), 0, "the next customer");
    assert_eq!(asked(&i, "ВЫБРАТЬ Реализация.СуммаДокумента, Реализация.Проведен, Реализация.Контрагент.Наименование ИЗ Документ.Реализация КАК Реализация"), ["20000|Да|Розничный покупатель"], "the sale");
    assert_eq!(asked(&i, "ВЫБРАТЬ Оплата.Сумма, Оплата.Проведен ИЗ Документ.Оплата КАК Оплата"), ["20000|Да"], "the money");
    assert_eq!(asked(&i, "ВЫБРАТЬ Остатки.СуммаОстаток ИЗ РегистрНакопления.Расчеты.Остатки(, Контрагент.Наименование = \"Розничный покупатель\") КАК Остатки"), Vec::<String>::new(), "nobody owes anything");
}

#[test]
fn a_sale_without_goods_in_stock_leaves_nothing_behind() {
    let i = shop(":memory:", "stock");
    let desk = desk(&i);
    (0..11).for_each(|_| choose(&i, &desk, "Витрина", 0));
    i.press(&desk, item(&desk, "Оплатить")).unwrap();
    assert!(said(&i).contains("не хватает"), "the reason is told");
    assert_eq!(column(&i, &desk, "Чек", "ЧекСколько"), ["11"], "the receipt stays");
    assert_eq!(asked(&i, "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Документ.Реализация КАК Реализация"), ["0"], "no document is left");
}
