//! The whole path: metadata from XML, BSL modules, posting, registers, queries.
use registr::interp::Interp;
use registr::objects::Obj;
use registr::value::Value;
use std::path::Path;
use std::rc::Rc;

/// An empty base: in memory, or with `REGISTR_PG=postgres://…` a new schema of that PostgreSQL database.
fn address() -> String {
    #[cfg(feature = "postgres")]
    if let Ok(url) = std::env::var("REGISTR_PG") {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let s = format!("test_{}_{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("CREATE SCHEMA {s}")).unwrap();
        return format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" });
    }
    ":memory:".into()
}
fn open(address: &str) -> Interp { Interp::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cfg"), address).unwrap() }
fn base() -> Interp {
    let i = open(&address());
    i.call_export("Тест.Начать", vec![]).unwrap();
    i
}
fn sell(i: &Interp, name: &str, n: &str) -> Result<(), String> {
    i.call_export("Тест.Продать", vec![Value::str(name), Value::Num(n.parse().unwrap())]).map(|_| ()).map_err(|x| x.to_string())
}
fn q(i: &Interp, text: &str) -> Result<String, String> {
    let r = i.query(text, &Rc::new(Obj::Struct(Default::default()))).map_err(|x| x.to_string())?;
    let rows = &r.last().unwrap().rows;
    Ok(rows.iter().map(|r| r.iter().map(|v| i.text(v).unwrap()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("; ").replace('\u{a0}', ""))
}
const LEFT: &str = "ВЫБРАТЬ О.Товар.Наименование КАК Имя, О.КоличествоОстаток ИЗ РегистрНакопления.Остатки.Остатки КАК О УПОРЯДОЧИТЬ ПО Имя";

#[test]
fn balance_is_exact_and_sale_reduces_it() {
    let i = base();
    assert_eq!(q(&i, LEFT).unwrap(), "Кольцо 10,5; Цепь 0,3");
    sell(&i, "Кольцо", "0.5").unwrap();
    // an item sold to zero leaves the balance
    sell(&i, "Цепь", "0.3").unwrap();
    assert_eq!(q(&i, LEFT).unwrap(), "Кольцо 10");
}
#[test]
fn sale_over_the_balance_is_refused_and_leaves_nothing() {
    let i = base();
    let x = sell(&i, "Кольцо", "11").unwrap_err();
    assert!(x.contains("Не удалось провести"), "{x}");
    assert_eq!(*i.messages.borrow(), ["Не хватает: Кольцо, 0,5"]);
    assert_eq!(q(&i, LEFT).unwrap(), "Кольцо 10,5; Цепь 0,3");
    assert_eq!(q(&i, "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Документ.Продажа КАК П").unwrap(), "0");
    assert_eq!(q(&i, "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Документ.Продажа.Товары КАК П").unwrap(), "0");
}
/// Two programs sell the last item at the same moment: one sale passes, the numbers do not repeat.
#[cfg(feature = "postgres")]
#[test]
fn two_sellers_cannot_oversell() {
    if std::env::var("REGISTR_PG").is_err() { return; }
    let a = address();
    let i = open(&a);
    i.call_export("Тест.Начать", vec![]).unwrap();
    let start = std::sync::Barrier::new(4);
    let good: u32 = std::thread::scope(|s| {
        let t: Vec<_> = (0..4).map(|_| s.spawn(|| { let i = open(&a); start.wait(); (0..5).map(|_| sell(&i, "Кольцо", "1").is_ok() as u32).sum::<u32>() })).collect();
        t.into_iter().map(|t| t.join().unwrap()).sum()
    });
    assert_eq!(good, 10);
    assert_eq!(q(&i, LEFT).unwrap(), "Кольцо 0,5; Цепь 0,3");
    assert_eq!(q(&i, "ВЫБРАТЬ КОЛИЧЕСТВО(*), КОЛИЧЕСТВО(РАЗЛИЧНЫЕ П.Номер) ИЗ Документ.Продажа КАК П").unwrap(), "10 10");
}
#[test]
fn transaction_takes_back_the_good_document_too() {
    let i = base();
    assert!(i.call_export("Тест.ПродатьДваВТранзакции", vec![]).is_err());
    assert_eq!(i.trans.get().0, 0);
    assert_eq!(q(&i, LEFT).unwrap(), "Кольцо 10,5; Цепь 0,3");
}
#[test]
fn refusal_before_writing() {
    let i = base();
    assert!(i.call_export("Тест.ПустаяПродажа", vec![]).is_err());
    assert_eq!(q(&i, "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Документ.Продажа КАК П").unwrap(), "0");
}
#[test]
fn posting_again_replaces_records_and_unposting_removes_them() {
    let i = base();
    i.call_export("Тест.Перепровести", vec![]).unwrap();
    assert_eq!(q(&i, LEFT).unwrap(), "Кольцо 20; Цепь 0,3");
    i.call_export("Тест.ОтменитьПриход", vec![]).unwrap();
    assert_eq!(q(&i, LEFT).unwrap(), "");
    assert_eq!(q(&i, "ВЫБРАТЬ П.Номер, П.Проведен ИЗ Документ.Приход КАК П").unwrap(), "000001 Нет");
}
#[test]
fn virtual_table_groups_by_used_dimensions_and_period() {
    let i = base();
    sell(&i, "Кольцо", "1").unwrap();
    sell(&i, "Кольцо", "2").unwrap();
    assert_eq!(q(&i, "ВЫБРАТЬ О.Склад, О.КоличествоОстаток ИЗ РегистрНакопления.Остатки.Остатки КАК О").unwrap(), "Главный 7,8");
    // the balance on a date does not include that very moment
    assert_eq!(q(&i, "ВЫБРАТЬ О.КоличествоОстаток ИЗ РегистрНакопления.Остатки.Остатки(ДАТАВРЕМЯ(2026, 1, 11, 12, 0, 0)) КАК О").unwrap(), "10,8");
    assert_eq!(q(&i, "ВЫБРАТЬ О.КоличествоПриход, О.КоличествоРасход, О.КоличествоОборот ИЗ РегистрНакопления.Остатки.Обороты(, , Месяц) КАК О").unwrap(), "10,8 3 7,8");
    assert_eq!(q(&i, "ВЫБРАТЬ О.КоличествоНачальныйОстаток, О.КоличествоРасход, О.КоличествоКонечныйОстаток ИЗ РегистрНакопления.Остатки.ОстаткиИОбороты(ДАТАВРЕМЯ(2026, 1, 11)) КАК О").unwrap(), "10,8 3 7,8");
}
#[test]
fn query_language() {
    let i = base();
    for (text, want) in [
        ("ВЫБРАТЬ Т.Наименование ИЗ Справочник.Товары КАК Т ГДЕ Т.Группа = ЗНАЧЕНИЕ(Перечисление.ГруппыТоваров.Серебро)", "Цепь"),
        ("ВЫБРАТЬ Т.Код, С.Количество ИЗ Справочник.Товары КАК Т ЛЕВОЕ СОЕДИНЕНИЕ Документ.Приход.Товары КАК С ПО С.Товар = Т.Ссылка И С.Количество > 9 УПОРЯДОЧИТЬ ПО Т.Код", "000000001 10,5; 000000002 "),
        ("ВЫБРАТЬ С.Товар.Наименование КАК Т, СУММА(С.Количество) КАК К, МАКСИМУМ(С.Количество) ИЗ Документ.Приход.Товары КАК С СГРУППИРОВАТЬ ПО С.Товар.Наименование ИМЕЮЩИЕ СУММА(С.Количество) < 9", "Цепь 0,3 0,2"),
        ("ВЫБРАТЬ 1 КАК А ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ 10 ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ 9 УПОРЯДОЧИТЬ ПО А УБЫВ", "10; 9; 1"),
        ("ВЫБРАТЬ ВЫБОР КОГДА 10 > 9 ТОГДА \"да\" ИНАЧЕ \"нет\" КОНЕЦ, НАЧАЛОПЕРИОДА(ДАТАВРЕМЯ(2026, 5, 17), КВАРТАЛ), 1 + 2 * 3", "да 01.04.2026 0:00:00 7"),
        ("ВЫБРАТЬ Т.Код ИЗ Справочник.Товары КАК Т ГДЕ Т.Наименование ПОДОБНО \"%ОЛЬ_О\"", "000000001"),
        ("ВЫБРАТЬ НАЧАЛОПЕРИОДА(ДАТАВРЕМЯ(2026, 12, 24, 5, 6, 7), НЕДЕЛЯ), КОНЕЦПЕРИОДА(ДАТАВРЕМЯ(2024, 2, 5), МЕСЯЦ), КОНЕЦПЕРИОДА(ДАТАВРЕМЯ(2026, 8, 5), ПОЛУГОДИЕ), МЕСЯЦ(ДАТАВРЕМЯ(2026, 8, 5)), ЧАС(ДАТАВРЕМЯ(2026, 12, 24, 5, 6, 7))", "21.12.2026 0:00:00 29.02.2024 23:59:59 31.12.2026 23:59:59 8 5"),
        ("ВЫБРАТЬ Т.Наименование КАК Н, Т.Ссылка КАК С ПОМЕСТИТЬ ВТ ИЗ Справочник.Товары КАК Т ГДЕ Т.Наименование <> \"Нет\"; ВЫБРАТЬ В.Н, СУММА(П.Количество) / 4 ИЗ ВТ КАК В ВНУТРЕННЕЕ СОЕДИНЕНИЕ Документ.Приход.Товары КАК П ПО П.Товар = В.С СГРУППИРОВАТЬ ПО В.Н УПОРЯДОЧИТЬ ПО В.Н", "Кольцо 2,625; Цепь 0,075"),
        ("SELECT T.Description FROM Catalog.Склады AS T", "Главный"),
    ] {
        // English names of standard attributes are not supported yet: the error says which name
        match q(&i, text) { Ok(r) => assert_eq!(r, want, "{text}"), Err(x) => assert!(text.starts_with("SELECT") && x.contains("Description"), "{text}: {x}") }
    }
}
#[test]
fn unsupported_is_an_error() {
    let i = base();
    for t in ["ВЫБРАТЬ Т.Код ИЗ Справочник.Товары КАК Т ИТОГИ ПО Код ИЕРАРХИЯ", "ВЫБРАТЬ Т.Код ИЗ Справочник.Товары КАК Т ИТОГИ ПО Нет", "ВЫБРАТЬ Т.НетТакого ИЗ Справочник.Товары КАК Т", "ВЫБРАТЬ 1 ИЗ Справочник.Нет КАК Т"] { assert!(q(&i, t).is_err(), "{t}"); }
}
#[test]
fn language() {
    let i = base();
    let r = i.call_export("Тест.Язык", vec![]).unwrap();
    assert_eq!(r.text().replace('\u{a0}', ""), "2|1|Да|28.02.2026|28.02.2026 0:00:00|3|-3|1|4|1234567,5|пусто|один|Деление на 0");
}
fn call(i: &Interp, f: &str) -> String { i.call_export(f, vec![]).unwrap().text().replace('\u{a0}', "") }
#[test]
fn value_table() {
    assert_eq!(call(&base(), "Тест.Таблица"), "0|3,5|10,4|2|А|нет|А 3,1; А 1,1; б 4,1; б 2,1|100; 1,1|3,1,1,1,4,1,2,1|А 4,2; б 6,2|б 6,2 7|7|Колонка «Нет» не найдена (Сортировать)");
}
#[test]
fn tabular_section_through_a_value_table() {
    let i = base();
    // sorting references goes by their text
    assert_eq!(call(&i, "Тест.СвернутьПриход"), "1 Цепь 0,3; 2 Кольцо 10,5");
    assert_eq!(q(&i, LEFT).unwrap(), "Кольцо 10,5; Цепь 0,3");
}
#[test]
fn totals() {
    let i = base();
    assert_eq!(call(&i, "Тест.Итоги"), "ОбщийИтог 10,8|Товар 1 Цепь 0,3 3|- 0,1|- 0,2|Товар 1 Кольцо 10,5 1|- 10,5|6");
    assert_eq!(q(&i, "ВЫБРАТЬ Т.Товар.Наименование КАК Т, Т.Количество КАК К ИЗ Документ.Приход.Товары КАК Т УПОРЯДОЧИТЬ ПО Т, К ИТОГИ СРЕДНЕЕ(К) ПО Т").unwrap(), "Кольцо 10,5; Кольцо 10,5; Цепь 0,15; Цепь 0,1; Цепь 0,2");
}
#[test]
fn dates_round_trip() {
    use registr::value::*;
    for d in (0..3_652_059).step_by(97).chain([0, 3_652_058]) {
        let (y, m, dd, ..) = split_date(d * 86400);
        assert_eq!(days(y, m, dd), d);
    }
    assert_eq!(split_date(0), (1, 1, 1, 0, 0, 0));
}
#[test]
fn a_long_number_fails_only_when_it_is_run() {
    let i = base();
    assert_eq!(call(&i, "Тест.Ожидание"), "3");
    assert!(i.call_export("Тест.ДлинноеЧисло", vec![]).unwrap_err().to_string().contains("Число"));
}
#[test]
fn functions_of_texts_and_first_rows_of_a_union() {
    let i = base();
    assert_eq!(q(&i, "ВЫБРАТЬ ВРЕГ(Т.Наименование), НРЕГ(Т.Наименование), ДлинаСтроки(Т.Наименование), ЛЕВ(Т.Наименование, 2), ПРАВ(Т.Наименование, 2), СтрНайти(Т.Наименование, \"ль\"), СтрЗаменить(Т.Наименование, \"ль\", \"р\"), СокрЛП(\" а \") ИЗ Справочник.Товары КАК Т ГДЕ Т.Наименование = \"Кольцо\"").unwrap(), "КОЛЬЦО кольцо 6 Ко цо 3 Корцо а");
    assert_eq!(q(&i, "ВЫБРАТЬ ПЕРВЫЕ 1 \"а\" КАК Имя, О.КоличествоОстаток КАК К ИЗ РегистрНакопления.Остатки.Остатки КАК О УПОРЯДОЧИТЬ ПО К УБЫВ").unwrap(), "а 10,8");
    assert_eq!(q(&i, "ВЫБРАТЬ ПЕРВЫЕ 1 \"а\" КАК Имя ИЗ РегистрНакопления.Остатки.Остатки КАК О ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ ПЕРВЫЕ 1 \"б\" ИЗ РегистрНакопления.Остатки.Остатки КАК О УПОРЯДОЧИТЬ ПО Имя").unwrap(), "а; б");
    sell(&i, "Кольцо", "2").unwrap();
    let r = i.query("ВЫБРАТЬ П.Ссылка, П.Товары.(НомерСтроки, Товар.Наименование КАК Имя) ИЗ Документ.Продажа КАК П", &Rc::new(Obj::Struct(Default::default()))).unwrap().pop().unwrap();
    assert_eq!(r.cols[1].0, "Товары");
    let Value::Obj(o) = &r.rows[0][1] else { panic!() };
    let Obj::Result(t) = &**o else { panic!() };
    assert_eq!((t.cols[1].0.as_str(), t.rows[0][1].text().as_str()), ("Имя", "Кольцо"));
    // no documents: no rows, no error
    assert_eq!(q(&i, "ВЫБРАТЬ П.Товары.(Товар) ИЗ Документ.Продажа КАК П ГДЕ ЛОЖЬ").unwrap(), "");
}
#[test]
fn turnovers_by_periods_keep_the_running_balance() {
    let i = base();
    sell(&i, "Кольцо", "1").unwrap();
    sell(&i, "Кольцо", "2").unwrap();
    sell(&i, "Цепь", "0.1").unwrap();
    let t = |p: &str, f: &str| q(&i, &format!("ВЫБРАТЬ О.Товар.Наименование КАК Имя, {f} КАК П, О.КоличествоНачальныйОстаток, О.КоличествоПриход, О.КоличествоРасход, О.КоличествоКонечныйОстаток ИЗ РегистрНакопления.Остатки.ОстаткиИОбороты(ДАТАВРЕМЯ(2026, 1, 1), ДАТАВРЕМЯ(2026, 1, 31, 23, 59, 59), {p}) КАК О УПОРЯДОЧИТЬ ПО Имя, П")).unwrap();
    assert_eq!(t("День", "ДЕНЬ(О.Период)"), "Кольцо 10 0 10,5 0 10,5; Кольцо 11 10,5 0 3 7,5; Цепь 10 0 0,3 0 0,3; Цепь 11 0,3 0 0,1 0,2");
    assert_eq!(t("Месяц", "О.Период"), "Кольцо 01.01.2026 0:00:00 0 10,5 3 7,5; Цепь 01.01.2026 0:00:00 0 0,3 0,1 0,2");
}
#[test]
fn dates_types_and_nested_joins() {
    let i = base();
    for (text, want) in [
        ("ВЫБРАТЬ ДОБАВИТЬКДАТЕ(ДАТАВРЕМЯ(2026, 1, 31), МЕСЯЦ, 1), ДОБАВИТЬКДАТЕ(ДАТАВРЕМЯ(2024, 2, 29), ГОД, -1), ДОБАВИТЬКДАТЕ(ДАТАВРЕМЯ(2026, 1, 1), СЕКУНДА, -1)", "28.02.2026 0:00:00 28.02.2023 0:00:00 31.12.2025 23:59:59"),
        ("ВЫБРАТЬ РАЗНОСТЬДАТ(ДАТАВРЕМЯ(2025, 12, 31, 23, 0, 0), ДАТАВРЕМЯ(2026, 1, 1, 1, 0, 0), ДЕНЬ), РАЗНОСТЬДАТ(ДАТАВРЕМЯ(2025, 12, 31), ДАТАВРЕМЯ(2026, 1, 1), ГОД), РАЗНОСТЬДАТ(ДАТАВРЕМЯ(2026, 3, 1), ДАТАВРЕМЯ(2026, 1, 1), МЕСЯЦ)", "1 1 -2"),
        ("ВЫБРАТЬ КВАРТАЛ(ДАТАВРЕМЯ(2026, 12, 24)), ДЕНЬГОДА(ДАТАВРЕМЯ(2024, 3, 1)), ДЕНЬНЕДЕЛИ(ДАТАВРЕМЯ(2026, 12, 24))", "4 61 4"),
        ("ВЫБРАТЬ Т.Наименование ИЗ Справочник.Товары КАК Т ГДЕ ТИПЗНАЧЕНИЯ(Т.Ссылка) = ТИП(Справочник.Товары) И ТИПЗНАЧЕНИЯ(Т.Наименование) = ТИП(СТРОКА) УПОРЯДОЧИТЬ ПО Т.Код", "Кольцо; Цепь"),
        // the inner pair is joined first: a good without a sale stays
        ("ВЫБРАТЬ Т.Наименование, С.Количество ИЗ Справочник.Товары КАК Т ЛЕВОЕ СОЕДИНЕНИЕ Документ.Приход.Товары КАК С ВНУТРЕННЕЕ СОЕДИНЕНИЕ Документ.Приход КАК Д ПО С.Ссылка = Д.Ссылка И С.Количество > 9 ПО С.Товар = Т.Ссылка УПОРЯДОЧИТЬ ПО Т.Код", "Кольцо 10,5; Цепь "),
        ("ВЫБРАТЬ ВЫБОР КОГДА СУММА(С.Количество) = 0 ТОГДА 0 ИНАЧЕ 1 / СУММА(С.Количество) КОНЕЦ ИЗ Документ.Приход.Товары КАК С ГДЕ С.Количество = 0.2", "5"),
    ] { assert_eq!(q(&i, text).as_deref(), Ok(want), "{text}"); }
}
