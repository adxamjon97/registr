//! The whole path: metadata from XML, BSL modules, posting, registers, queries.
use andoza::bsl_text;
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
        postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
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
fn the_sets_of_a_document_are_a_collection() {
    assert_eq!(base().call_export("Тест.НаборыДвижений", vec![]).unwrap().text(), "1 ОстаткиДа Да Да", "how many, each one, found by name, not found");
}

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
    // a table stays in the rows of its documents, those of the totals have none
    let r = i.query("ВЫБРАТЬ П.Номер КАК Номер, 5 КАК Сумма, П.Товары.(Товар) ИЗ Документ.Продажа КАК П ИТОГИ СУММА(Сумма) ПО ОБЩИЕ", &Rc::new(Obj::Struct(Default::default()))).unwrap().pop().unwrap();
    assert_eq!(r.rows.iter().map(|r| (r[1].text(), matches!(&r[2], Value::Obj(_)))).collect::<Vec<_>>(), [("5".to_string(), false), ("5".into(), true)]);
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
#[test]
fn a_manager_of_a_register_gives_tables_and_selections() {
    let i = base();
    sell(&i, "Кольцо", "0.5").unwrap();
    let run = |t: &str| i.call_export("Код.Пуск", vec![Value::str(t)]).map(|v| i.text(&v).unwrap().replace('\u{a0}', "")).map_err(|x| x.to_string());
    const M: &str = "М = РегистрыНакопления.Остатки; Товар = Справочники.Товары.НайтиПоНаименованию(\"Кольцо\"); Отбор = Новый Структура(\"Товар\", Товар); ";
    for (t, r) in [
        ("Т = М.Остатки(, Отбор); Р = \"\" + Т.Количество() + \" \" + Т[0].Товар + \" \" + Т[0].Склад + \" \" + Т[0].Количество", "1 Кольцо Главный 10"),
        ("Т = М.Остатки('20260111', Отбор, \"Товар\", \"Количество\"); Р = \"\" + Т.Колонки.Количество() + \" \" + Т[0].Количество", "2 10,5"),
        ("Т = М.Остатки(, , \"Склад\"); Р = \"\" + Т.Количество() + \" \" + Т[0].Количество", "1 10,3"),
        ("Т = М.Обороты('20260111', '20260112', Отбор, \"Товар\"); Р = Т[0].Количество", "-0,5"),
        ("В = М.Выбрать('20260110', '20260110235959', Отбор); Р = 0; Пока В.Следующий() Цикл Р = Р + В.Количество; КонецЦикла", "10,5"),
        ("В = М.Выбрать(); В.Следующий(); В2 = М.ВыбратьПоРегистратору(В.Регистратор); Р = 0; Пока В2.Следующий() Цикл Р = Р * 10 + В2.НомерСтроки; КонецЦикла", "123"),
    ] { assert_eq!(run(&format!("{M}{t}")).unwrap_or_else(|x| x), r, "{t}"); }
    assert!(run(&format!("{M}Р = М.Остатки(, , \"Цвет\")")).unwrap_err().contains("нет поля «Цвет»"));
    // two fields at once are looked for in a nested query, one that sees the row outside too
    assert_eq!(q(&i, "ВЫБРАТЬ П.Количество ИЗ РегистрНакопления.Остатки КАК П ГДЕ (П.Товар, П.Склад) В (ВЫБРАТЬ О.Товар, О.Склад ИЗ РегистрНакопления.Остатки.Остатки КАК О ГДЕ О.КоличествоОстаток > 5) УПОРЯДОЧИТЬ ПО П.Количество").unwrap(), "0,5; 10,5");
    assert_eq!(q(&i, "ВЫБРАТЬ П.Количество ИЗ РегистрНакопления.Остатки КАК П ГДЕ НЕ (П.Товар, П.Количество) В (ВЫБРАТЬ Д.Товар, Д.Количество ИЗ Документ.Приход.Товары КАК Д ГДЕ Д.Ссылка = П.Регистратор) УПОРЯДОЧИТЬ ПО П.Количество").unwrap(), "0,5");
}
#[test]
fn a_change_of_another_is_not_lost() {
    let i = base();
    let run = |t: &str| i.call_export("Код.Пуск", vec![Value::str(t)]).map(|v| i.text(&v).unwrap()).map_err(|x| x.to_string());
    const T: &str = "С = Справочники.Товары.НайтиПоНаименованию(\"Кольцо\"); А = С.ПолучитьОбъект(); Б = С.ПолучитьОбъект(); ";
    // the same object is written many times, the other one is late
    let x = run(&format!("{T}А.Наименование = \"Перстень\"; А.Записать(); А.Записать(); Р = \"\" + (А.ВерсияДанных <> Б.ВерсияДанных); Б.Наименование = \"Обруч\"; Б.Записать()")).unwrap_err();
    assert!(x.contains("изменён или удалён"), "{x}");
    assert_eq!(q(&i, "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Справочник.Товары КАК Т ГДЕ Т.Наименование = \"Перстень\"").unwrap(), "1");
    let t = T.replace("Кольцо", "Перстень");
    // read again, it is written
    assert_eq!(run(&format!("{t}А.Записать(); Б.Прочитать(); Б.Наименование = \"Кольцо\"; Б.Записать(); Р = Б.Наименование")).unwrap(), "Кольцо");
    // what a rolled back transaction has written does not stand in the way
    assert_eq!(run(&format!("{T}НачатьТранзакцию(); А.Записать(); А.Записать(); ОтменитьТранзакцию(); А.Наименование = \"Серьга\"; А.Записать(); Р = А.Наименование")).unwrap(), "Серьга");
    let x = run("С = Справочники.Товары.СоздатьЭлемент(); С.Наименование = \"Брошь\"; С.Записать(); С.Записать(); Б = С.Ссылка.ПолучитьОбъект(); С.Удалить(); Б.Записать()").unwrap_err();
    assert!(x.contains("изменён или удалён"), "{x}");
}
#[test]
fn what_is_used_is_found_and_not_deleted() {
    let i = base();
    sell(&i, "Кольцо", "1").unwrap();
    let run = |t: &str| i.call_export("Код.Пуск", vec![Value::str(t)]).map(|v| i.text(&v).unwrap()).map_err(|x| x.to_string());
    const T: &str = "Кольцо = Справочники.Товары.НайтиПоНаименованию(\"Кольцо\"); Н = Справочники.Товары.СоздатьЭлемент(); Н.Наименование = \"Брошь\"; Н.Записать(); М = Новый Массив; М.Добавить(Кольцо); М.Добавить(Н.Ссылка); ";
    // two documents and the records of both
    assert_eq!(run(&format!("{T}Т = НайтиПоСсылкам(М); Р = \"\"; Для Каждого С Из Т Цикл Р = Р + С.Ссылка + \" \" + ТипЗнч(С.Данные) + \" \" + С.Метаданные.Имя + \"; \" КонецЦикла")).unwrap().matches("Кольцо").count(), 4);
    assert_eq!(run(&format!("{T}Б = Н.Ссылка.ПолучитьОбъект(); Б.УстановитьПометкуУдаления(Истина); Если НайтиПомеченныеНаУдаление()[0] <> Н.Ссылка Тогда ВызватьИсключение \"метка\" КонецЕсли; Б.Удалить(); О = Новый Массив; О.Добавить(Метаданные.Документы.Продажа); Р = НайтиПоСсылкам(М, О).Количество()")).unwrap(), "1");
    assert_eq!(run(&format!("{T}Т = Новый ТаблицаЗначений; УдалитьОбъекты(М, Истина, Т); Р = \"\" + Т.Количество() + (Кольцо.ПолучитьОбъект() = Неопределено) + (Н.Ссылка.ПолучитьОбъект() = Неопределено)")).unwrap(), "4НетДа");
    // together with all documents that have it nothing is in the way
    assert_eq!(run(&format!("{T}Для Каждого В Из Новый Структура(\"А, Б\", Документы.Приход.Выбрать(), Документы.Продажа.Выбрать()) Цикл Пока В.Значение.Следующий() Цикл М.Добавить(В.Значение.Ссылка) КонецЦикла КонецЦикла; Т = Новый ТаблицаЗначений; УдалитьОбъекты(М, , Т); Р = \"\" + Т.Количество() + (Кольцо.ПолучитьОбъект() = Неопределено)")).unwrap(), "0Да");
    assert_eq!(q(&i, "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ РегистрНакопления.Остатки КАК П").unwrap(), "0");
}

#[test]
fn changes_of_two_are_put_together() {
    let i = base();
    sell(&i, "Кольцо", "1").unwrap();
    let find = |n: &str| i.cfg.objects.iter().position(|o| o.name == n && o.kind.stored()).unwrap();
    let e = |x: registr::interp::Exc| x.to_string();
    use registr::ui::{Edit, Form};
    let set = |f: &mut Form, n: &str, v: &str| { let k = f.fields.iter().position(|x| x.name == n).unwrap(); f.cells[k].edit = Edit::Text(v.into()) };
    let of = |f: &Form, n: &str| { let k = f.fields.iter().position(|x| x.name == n).unwrap(); if let Edit::Text(t) = &f.cells[k].edit { t.clone() } else { String::new() } };
    let goods = find("Товары");
    let id = registr::ui::choices(&i, goods).unwrap().into_iter().find(|c| c.text == "Кольцо").unwrap().id;
    let open = |m: usize, id| Form::open(&i, m, Some(id)).unwrap();
    let (mut a, mut b) = (open(goods, id), open(goods, id));
    // nobody has changed anything: no question
    assert!(i.clash(a.object()).map_err(e).unwrap().is_none());
    set(&mut a, "Код", "К-1");
    set(&mut a, "Наименование", "Кольцо Лолы");
    assert!(a.write(&i, None));
    set(&mut b, "Наименование", "Кольцо моё");
    assert!(!b.write(&i, None));
    let c = i.clash(b.object()).map_err(e).unwrap().unwrap();
    assert_eq!((c.points.len(), c.points[0].label.as_str(), c.points[0].mine.0.as_str(), c.points[0].theirs.0.as_str()), (1, "Наименование", "Кольцо моё", "Кольцо Лолы"));
    assert!(c.theirs.iter().any(|t| t == "Код") && c.mine.is_empty() && !c.computer.is_empty());
    assert!((registr::value::now() - c.when.unwrap()).abs() < 60);
    i.settle(b.object(), &c, &[false]);
    b.again(&i).unwrap();
    assert!(b.write(&i, None), "{:?}", b.error);
    let c = open(goods, id);
    assert_eq!((of(&c, "Код").trim(), of(&c, "Наименование").as_str()), ("К-1", "Кольцо моё"));
    // rows of a document: one has added, another has changed
    let doc = find("Приход");
    let id = registr::ui::choices(&i, doc).unwrap()[0].id;
    let (mut a, mut b) = (open(doc, id), open(doc, id));
    let n = a.tabs[0].rows.len();
    let row = a.tabs[0].rows[0].clone();
    a.tabs[0].rows.push(row);
    assert!(a.write(&i, None), "{:?}", a.error);
    let k = b.tabs[0].fields.iter().position(|f| f.name == "Количество").unwrap();
    b.tabs[0].rows[0][k].edit = Edit::Text("77".into());
    assert!(!b.write(&i, None));
    let c = i.clash(b.object()).map_err(e).unwrap().unwrap();
    assert_eq!(c.points.len(), 1);
    assert!(c.points[0].theirs.1.starts_with("добавлена: Кольцо") && c.points[0].mine.1.starts_with("изменена: Кольцо"), "{:?}", c.points[0]);
    i.settle(b.object(), &c, &[true]);
    b.again(&i).unwrap();
    assert_eq!(b.tabs[0].rows.len(), n + 1);
    assert!(b.write(&i, None), "{:?}", b.error);
}
#[test]
fn marked_objects_go_when_nothing_needs_them() {
    let i = base();
    sell(&i, "Кольцо", "1").unwrap();
    let goods = i.cfg.objects.iter().position(|o| o.name == "Товары" && o.kind.stored()).unwrap();
    i.call_export("Код.Пуск", vec![Value::str("Н = Справочники.Товары.СоздатьЭлемент(); Н.Наименование = \"Брошь\"; Н.Записать()")]).unwrap();
    let id = |n: &str| (goods, registr::ui::choices(&i, goods).unwrap().into_iter().find(|c| c.text == n).unwrap().id);
    assert!(i.turn_mark(id("Брошь")).unwrap() && i.turn_mark(id("Кольцо")).unwrap());
    let t = registr::ui::list(&i, goods).unwrap();
    assert_eq!(t.marked.iter().filter(|m| **m).count(), 2);
    let m = i.marked_objects().unwrap();
    assert_eq!((m.free.len(), m.free[0].1.as_str(), m.held.len(), m.held[0].1.as_str()), (1, "Брошь", 1, "Кольцо"));
    assert!(m.held[0].2.iter().any(|p| p.open.is_some() && p.text.contains("Приход")), "{:?}", m.held[0].2);
    assert_eq!(i.places(id("Кольцо")).unwrap().len(), m.held[0].2.len());
    // what is in use stays even when it is asked to go
    assert_eq!(i.delete_marked(&[id("Брошь"), id("Кольцо")]).unwrap(), 1);
    assert!(!i.turn_mark(id("Кольцо")).unwrap() && i.marked_objects().unwrap().held.is_empty());
}

#[test]
fn a_selection_of_a_manager_gives_objects() {
    let i = base();
    let run = |t: &str| i.call_export("Код.Пуск", vec![Value::str(t)]).map(|v| i.text(&v).unwrap()).map_err(|x| x.to_string());
    const T: &str = "В = Справочники.Товары.Выбрать(); ";
    assert_eq!(run(&format!("{T}В.Следующий(); О = В.ПолучитьОбъект(); О.Наименование = \"Брошь\"; О.Записать(); Р = О.Ссылка.Наименование + \" \" + В.Метаданные().Имя")).unwrap(), "Брошь Товары");
    assert!(run(&format!("{T}В.ПолучитьОбъект()")).unwrap_err().contains("не стоит на записи"));
    // a selection of a query has no objects, as in 1C
    assert!(run("З = Новый Запрос(\"ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Товары КАК Т\"); В = З.Выполнить().Выбрать(); В.Следующий(); В.ПолучитьОбъект()").unwrap_err().contains("не обнаружен"));
}

const LIVE: &str = bsl_text! {
    |
    |Процедура ПередЗаписью(Отказ, РежимЗаписи, РежимПроведения)
    |  Если ЗначениеЗаполнено(Склад) И Склад.Наименование = "Нет" Тогда Отказ = Истина; КонецЕсли;
    |КонецПроцедуры
    |Процедура ОбработкаПроведения(Отказ, РежимПроведения)
    |  Если РежимПроведения = РежимПроведенияДокумента.Оперативный Тогда Сообщить("сейчас"); КонецЕсли;
    |  Если РежимПроведения = РежимПроведенияДокумента.Неоперативный Тогда Сообщить("потом"); КонецЕсли;
    |КонецПроцедуры
    |
};
const POST: &str = bsl_text! {
    |
    |Функция Новый(Дата) Экспорт Д = Документы.Приход.СоздатьДокумент(); Д.Дата = Дата; Возврат Д; КонецФункции
    |Процедура Так(Д) Экспорт Д.Записать(РежимЗаписиДокумента.Проведение, РежимПроведенияДокумента.Оперативный); КонецПроцедуры
    |Процедура Просто(Д) Экспорт Д.Записать(РежимЗаписиДокумента.Проведение); КонецПроцедуры
    |Функция Отметки() Экспорт М = Новый Массив; Для Н = 1 По 5 Цикл М.Добавить(ПолучитьОперативнуюОтметкуВремени()); КонецЦикла; Возврат М; КонецФункции
    |Функция Свойство(Имя) Экспорт Возврат Метаданные.Документы[Имя].ОперативноеПроведение = Метаданные.СвойстваОбъектов.ОперативноеПроведение.Разрешить; КонецФункции
    |Функция Раньше(А, Б) Экспорт Возврат А.МоментВремени().Сравнить(Б.МоментВремени()); КонецФункции
    |
};
/// Operative posting: of today only, each document at a moment of its own.
#[test]
fn a_document_of_today_is_posted_at_its_moment() {
    let d = std::env::temp_dir().join(format!("registr-live-{}", std::process::id()));
    fn copy(a: &Path, b: &Path) { std::fs::create_dir_all(b).unwrap(); for e in std::fs::read_dir(a).unwrap() { let e = e.unwrap(); if e.path().is_dir() { copy(&e.path(), &b.join(e.file_name())) } else { std::fs::copy(e.path(), b.join(e.file_name())).unwrap(); } } }
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cfg"), &d);
    let change = |f: &str, by: &dyn Fn(String) -> String| { let p = d.join(f); std::fs::write(&p, by(std::fs::read_to_string(&p).unwrap())).unwrap() };
    change("Documents/Приход.xml", &|s| s.replace("<Autonumbering>", "<RealTimePosting>Allow</RealTimePosting><Autonumbering>"));
    change("Documents/Приход/Ext/ObjectModule.bsl", &|_| LIVE.into());
    change("CommonModules/Тест/Ext/Module.bsl", &|s| s + POST);
    let i = Interp::open(&d, &address()).unwrap();
    let call = |f: &str, a: Vec<Value>| i.call_export(&format!("Тест.{f}"), a).map_err(|x| x.to_string());
    let said = || i.messages.borrow_mut().drain(..).collect::<Vec<_>>().join(" ");
    let date = |v: &Value| if let Value::Date(d) = i.get(v, "дата").unwrap() { d } else { panic!() };
    let now = || registr::value::now();
    let new = |t: i64| call("Новый", vec![Value::Date(t)]).unwrap();
    let is = |v: Value, w: bool| assert!(v.eq(&Value::Bool(w)));
    is(call("Свойство", vec![Value::str("Приход")]).unwrap(), true);
    is(call("Свойство", vec![Value::str("Продажа")]).unwrap(), false);
    // a module says the mode itself, and dates stay as they are
    let old = new(now() - 86_400 * 3);
    let t = date(&old);
    call("Просто", vec![old.clone()]).unwrap();
    assert_eq!((said().as_str(), date(&old)), ("потом", t));
    let mine = new(now());
    call("Так", vec![mine.clone()]).unwrap();
    assert_eq!(said(), "сейчас");
    let later = new(now() + 86_400 * 2);
    let x = call("Так", vec![later.clone()]).unwrap_err();
    assert!(x.contains("больше текущей") && said().is_empty(), "{x}");
    assert_eq!(q(&i, "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Документ.Приход КАК П").unwrap(), "2");
    let sale = i.create_object(i.cfg.objects.iter().position(|o| o.name == "Продажа").unwrap()).unwrap();
    assert!(call("Так", vec![sale]).unwrap_err().contains("запрещено"));
    // moments never repeat
    let Value::Obj(m) = call("Отметки", vec![]).unwrap() else { panic!() };
    let Obj::Array(m) = &*m else { panic!() };
    let m: Vec<i64> = m.borrow().iter().map(|v| if let Value::Date(d) = v { *d } else { panic!() }).collect();
    assert!(m.windows(2).all(|w| w[0] < w[1]) && m[0] >= now() - 5 && m[4] < now() + 10, "{m:?}");
    // the window: the date says which way; documents of today go in the order they are posted in
    let press = |v: &Value| {
        i.call_method(v, "Записать", vec![]).unwrap();
        let Value::Ref(m, id) = i.get(v, "ссылка").unwrap() else { panic!() };
        let mut f = registr::ui::Form::open(&i, m as usize, Some(id)).unwrap();
        let r = f.write(&i, Some("Проведение"));
        i.call_method(v, "Прочитать", vec![]).unwrap();
        (r, format!("{}{}", said(), f.error.map(|e| format!("{e:?}")).unwrap_or_default()))
    };
    let (a, b) = (new(now()), new(now()));
    for d in [&b, &a] { let (r, x) = press(d); assert!(r && x.contains("сейчас"), "{x}"); }
    assert!(date(&a) > date(&b) && date(&b) > m[4]);
    assert!(call("Раньше", vec![b.clone(), a.clone()]).unwrap().eq(&Value::int(-1)));
    let (r, x) = press(&old);
    assert!(r && x.contains("потом") && date(&old) == t, "{x}");
    let (r, x) = press(&later);
    assert!(!r && x.contains("больше текущей"), "{x}");
    let _ = std::fs::remove_dir_all(d);
}
