//! Code laid out by the rules of `src/style.rs`: words of a query stay the same, a module that is laid out once does not change again.
use andoza::{bsl_text, text};
use registr::style::{hints, module, query};

#[test]
fn a_query_is_laid_out() {
    let q = "выбрать первые 10 Т.Ссылка, Т.Вид.Имя КАК Вид, естьnull(О.Остаток,0) Остаток, выбор когда Т.Цена>0 и Т.Вес<>-1 тогда Т.Цена*2 иначе 0 конец как Цена из Справочник.Товары КАК Т левое соединение РегистрНакопления.Остатки.Остатки(&Дата, Склад=&Склад и Товар в (выбрать Х.Ссылка из Справочник.Товары как Х)) КАК О по Т.Ссылка=О.Товар и О.Остаток>0 где не Т.ПометкаУдаления и Т.Дата между &А и &Б и (Т.Весовой или Т.Акция) упорядочить по Остаток убыв, Вид;уничтожить ВТ";
    let want = text! {
        |ВЫБРАТЬ ПЕРВЫЕ 10
        |  Т.Ссылка КАК Ссылка,
        |  Т.Вид.Имя КАК Вид,
        |  ЕСТЬNULL(О.Остаток, 0) КАК Остаток,
        |  ВЫБОР
        |    КОГДА Т.Цена > 0
        |      И Т.Вес <> -1
        |      ТОГДА Т.Цена * 2
        |    ИНАЧЕ 0
        |  КОНЕЦ КАК Цена
        |ИЗ
        |  Справочник.Товары КАК Т
        |    ЛЕВОЕ ВНЕШНЕЕ СОЕДИНЕНИЕ
        |    РегистрНакопления.Остатки.Остатки(
        |      &Дата,
        |      Склад = &Склад
        |        И Товар В
        |          (ВЫБРАТЬ
        |            Х.Ссылка
        |          ИЗ
        |            Справочник.Товары КАК Х)) КАК О
        |    ПО Т.Ссылка = О.Товар
        |      И О.Остаток > 0
        |ГДЕ
        |  НЕ Т.ПометкаУдаления
        |  И Т.Дата МЕЖДУ &А И &Б
        |  И (Т.Весовой
        |    ИЛИ Т.Акция)
        |УПОРЯДОЧИТЬ ПО
        |  Остаток УБЫВ,
        |  Вид ВОЗР
        |;
        |////////////////////////////////////////
        |УНИЧТОЖИТЬ ВТ
    };
    let got = query(q).unwrap();
    assert_eq!(got, want);
    assert_eq!(query("ВЫБРАТЬ А.Б ИЗ Справочник.А КАК А // зачем"), None);
    assert_eq!(query("ВЫБРАТЬ А.Б ИЗ"), None);
}
#[test]
fn a_parameter_may_be_called_like_a_keyword() {
    let laid = query("ВЫБРАТЬ Продажи.Товар ИЗ РегистрНакопления.Продажи.Обороты(&Начало, &Конец, , ) КАК Продажи УПОРЯДОЧИТЬ ПО Продажи.Конец").unwrap();
    assert!(laid.ends_with(") КАК Продажи\nУПОРЯДОЧИТЬ ПО\n  Продажи.Конец ВОЗР"), "{laid}");
}
#[test]
fn groups_totals_and_unions() {
    let q = "ВЫБРАТЬ П.Товар, ГОД(П.Период) КАК Год, СУММА(П.Сумма) КАК Сумма ПОМЕСТИТЬ ВТ ИЗ РегистрНакопления.Продажи КАК П СГРУППИРОВАТЬ ПО П.Товар, ГОД(П.Период) ИМЕЮЩИЕ СУММА(П.Сумма) > 1000 ОБЪЕДИНИТЬ ВСЕ ВЫБРАТЬ НЕОПРЕДЕЛЕНО, 0, 0; ВЫБРАТЬ А.Год КАК Год, А.Сумма КАК Сумма ИЗ ВТ КАК А ИТОГИ СУММА(Сумма) ПО ОБЩИЕ, Год";
    assert_eq!(query(q).unwrap(), text! {
        |ВЫБРАТЬ
        |  П.Товар КАК Товар,
        |  ГОД(П.Период) КАК Год,
        |  СУММА(П.Сумма) КАК Сумма
        |ПОМЕСТИТЬ
        |  ВТ
        |ИЗ
        |  РегистрНакопления.Продажи КАК П
        |СГРУППИРОВАТЬ ПО
        |  П.Товар,
        |  ГОД(П.Период)
        |ИМЕЮЩИЕ
        |  СУММА(П.Сумма) > 1000
        |ОБЪЕДИНИТЬ ВСЕ
        |ВЫБРАТЬ
        |  НЕОПРЕДЕЛЕНО,
        |  0,
        |  0
        |;
        |////////////////////////////////////////
        |ВЫБРАТЬ
        |  А.Год КАК Год,
        |  А.Сумма КАК Сумма
        |ИЗ
        |  ВТ КАК А
        |ИТОГИ
        |  СУММА(Сумма)
        |ПО
        |  ОБЩИЕ,
        |  Год
    });
}
#[test]
fn a_module_is_laid_out() {
    let m = bsl_text! {
        |Процедура А(Б,
        |  В)
        |
        |  Товары = Новый Массив;
        |  Цена = "а = б"; // цена
        |
        |  Запрос = Новый Запрос("ВЫБРАТЬ Т.Имя ИЗ Справочник.Т КАК Т ГДЕ Т.Имя = ""я""");
        |  Текст = "ВЫБРАТЬ " + Поле;
        |
        |КонецПроцедуры
        |
    };
    let want = text! {
        |Процедура А(Б,
        |  В)
        |  Товары = Новый Массив();
        |  Цена   = "а = б"; // цена
        |  
        |  Запрос = Новый Запрос("
        |    |ВЫБРАТЬ
        |    |  Т.Имя КАК Имя
        |    |ИЗ
        |    |  Справочник.Т КАК Т
        |    |ГДЕ
        |    |  Т.Имя = ""я""
        |    |");
        |  
        |  Текст = "ВЫБРАТЬ " + Поле;
        |КонецПроцедуры
        |
    };
    assert_eq!(module(m), want);
    assert_eq!(module(want), want);
    assert_eq!(module(&m.replace('\n', "\r\n")), want.replace('\n', "\r\n"));
    assert_eq!(module("Если (((\n\nА = 1"), "Если (((\n\nА = 1");
}
#[test]
fn a_person_is_told_of_the_rest() {
    let m = bsl_text! {
        |Функция ПолучитьЦену(А) Экспорт
        |  Если А.Есть = Истина Тогда
        |    Б = Окр(А, 2);
        |  КонецЕсли;
        |  В = "а" + Б + "в" + Г;
        |  Попытка
        |    Д();
        |  Исключение
        |  КонецПопытки;
        |  Е = Истина;
        |КонецФункции
        |// Есть описание
        |&НаСервере
        |Процедура Ж() Экспорт
        |КонецПроцедуры
    };
    assert_eq!(hints(m).iter().map(|h| (h.line, h.from, h.to)).collect::<Vec<_>>(), [(1, 9, 21), (1, 9, 21), (2, 14, 15), (3, 7, 10), (5, 10, 11), (8, 2, 12)]);
}
/// All our own modules: what is laid out is read, and laid out again it does not change.
#[test]
fn our_modules_stay_whole() {
    fn walk(p: &std::path::Path, out: &mut Vec<std::path::PathBuf>) { for f in std::fs::read_dir(p).into_iter().flatten().flatten() { let f = f.path(); if f.is_dir() { walk(&f, out) } else if f.extension().is_some_and(|e| e == "bsl") { out.push(f) } } }
    let mut v = vec![];
    for d in std::env::var("STYLE_DIR").unwrap_or("examples,tests".into()).split(',') { walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(d), &mut v); }
    let none = Default::default();
    let (mut n, mut changed) = (0, 0);
    for f in &v {
        let t = std::fs::read_to_string(f).unwrap();
        let t = t.trim_start_matches('\u{feff}');
        let one = module(t);
        assert!(registr::parser::parse_module("", t, &none).is_err() || registr::parser::parse_module("", &one, &none).is_ok(), "{f:?}");
        let two = module(&one);
        if two != one { let k = one.lines().zip(two.lines()).position(|(a, b)| a != b).unwrap_or(0); panic!("{f:?} {k}\n{}\n----\n{}", one.lines().skip(k.saturating_sub(3)).take(8).collect::<Vec<_>>().join("\n"), two.lines().skip(k.saturating_sub(3)).take(8).collect::<Vec<_>>().join("\n")) }
        hints(&one);
        n += 1; changed += (one != t) as u32;
    }
    eprintln!("{n} modules, {changed} changed");
}

#[test]
fn long_lines_are_told_from_the_column_they_pass() {
    let text = format!("{}\n\t\t{}\n{}   \n", "а".repeat(121), "б".repeat(117), "в".repeat(120));
    let places: Vec<_> = registr::style::long(&text, 120).into_iter().map(|h| (h.line, h.from, h.to)).collect();

    assert_eq!(places, [(1, 121, 122), (2, 119, 120)]);
}
