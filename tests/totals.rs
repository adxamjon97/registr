//! Monthly totals of registers: a query gives the same with them and without them, whatever was written, moved, taken off or deleted.
use andoza::bsl_text;
use registr::interp::Interp;
use registr::objects::Obj;
use registr::value::{DAY, Value, make_date};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

fn address() -> String {
    #[cfg(feature = "postgres")]
    if let Ok(url) = std::env::var("REGISTR_PG") {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let s = format!("totals_{}_{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
        return format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" });
    }
    ":memory:".into()
}
const CODE: &str = bsl_text!(
    r#"
    |
    |Процедура Подготовить() Экспорт
    |  Для К = 1 По 3 Цикл Новое(Справочники.Товары, "Т" + К); КонецЦикла;
    |  Для К = 1 По 2 Цикл Новое(Справочники.Склады, "С" + К); КонецЦикла;
    |  Для К = 1 По 12 Цикл
    |    Д = Документы.Приход.СоздатьДокумент();
    |    Д.Дата = '20250101' + К;
    |    Д.Записать();
    |  КонецЦикла;
    |КонецПроцедуры
    |// Строки: массив структур Период, Товар, Склад, Вид, Количество, Активность
    |Процедура Двигать(НомерДокумента, Строки, Замещать) Экспорт
    |  В = Документы.Приход.Выбрать();
    |  Для К = 1 По НомерДокумента Цикл В.Следующий(); КонецЦикла;
    |  Для Каждого Имя Из СтрРазделить("Остатки,Продано", ",") Цикл
    |    Н = РегистрыНакопления[Имя].СоздатьНаборЗаписей();
    |    Н.Отбор.Регистратор.Установить(В.Ссылка);
    |    Для Каждого С Из Строки Цикл
    |      З = Н.Добавить();
    |      З.Период = С.Период;
    |      Если Имя = "Остатки" Тогда З.ВидДвижения = ?(С.Вид = 0, ВидДвиженияНакопления.Приход, ВидДвиженияНакопления.Расход); КонецЕсли;
    |      З.Товар = Справочники.Товары.НайтиПоНаименованию("Т" + С.Товар);
    |      З.Склад = Справочники.Склады.НайтиПоНаименованию("С" + С.Склад);
    |      З.Количество = С.Количество;
    |      З.Активность = С.Активность;
    |    КонецЦикла;
    |    Н.Записать(Замещать);
    |  КонецЦикла;
    |КонецПроцедуры
    |Процедура Удалить(НомерДокумента) Экспорт
    |  В = Документы.Приход.Выбрать();
    |  Для К = 1 По НомерДокумента Цикл В.Следующий(); КонецЦикла;
    |  В.Ссылка.ПолучитьОбъект().Удалить();
    |  Д = Документы.Приход.СоздатьДокумент();
    |  Д.Дата = '20250101' + НомерДокумента;
    |  Д.Записать();
    |КонецПроцедуры
    |Процедура Товары() Экспорт
    |  Для К = 4 По 500 Цикл Новое(Справочники.Товары, "Т" + К); КонецЦикла;
    |КонецПроцедуры
    |Процедура Пересчитать() Экспорт
    |  РегистрыНакопления.Остатки.ПересчитатьИтоги();
    |КонецПроцедуры
    |
    "#
);
fn copy(a: &Path, b: &Path) { std::fs::create_dir_all(b).unwrap(); for e in std::fs::read_dir(a).unwrap() { let e = e.unwrap(); if e.path().is_dir() { copy(&e.path(), &b.join(e.file_name())) } else { std::fs::copy(e.path(), b.join(e.file_name())).unwrap(); } } }
/// The configuration of the tests with one more register, of turnovers only.
fn cfg() -> std::path::PathBuf {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let d = std::env::temp_dir().join(format!("registr-totals-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&d);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cfg"), &d);
    let edit = |p: &str, f: &dyn Fn(String) -> String, to: &str| { let t = std::fs::read_to_string(d.join(p)).unwrap(); std::fs::write(d.join(to), f(t)).unwrap(); };
    edit("CommonModules/Тест/Ext/Module.bsl", &|t| t + CODE, "CommonModules/Тест/Ext/Module.bsl");
    edit("AccumulationRegisters/Остатки.xml", &|t| t.replace("f9adb1a7", "a9adb1a7").replace("b9d8a575", "a9d8a575").replace("ce7a7dba", "ae7a7dba").replace("bcbe8319", "acbe8319").replace("<Name>Остатки", "<Name>Продано").replace(">Balance<", ">Turnovers<"), "AccumulationRegisters/Продано.xml");
    for n in ["Приход", "Продажа"] { let p = format!("Documents/{n}.xml"); edit(&p, &|t| { let x = "<xr:Item>AccumulationRegister.Остатки</xr:Item>"; assert!(t.contains(x), "{t}"); t.replace(x, &format!("{x}{}", x.replace("Остатки", "Продано"))) }, &p); }
    d
}
struct Rnd(u64);
impl Rnd { fn to(&mut self, n: u64) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 % n } }
fn put(v: Vec<(&str, Value)>) -> Value { let s = RefCell::new(vec![]); for (n, x) in v { registr::interp::struct_put(&s, n, x).unwrap(); } Value::Obj(Rc::new(Obj::Struct(s))) }
fn ask(i: &Interp, text: &str, p: &Value) -> Vec<String> {
    let Value::Obj(p) = p else { unreachable!() };
    let r = i.query(text, p).unwrap_or_else(|x| panic!("{}\n{text}", x.text));
    let mut v: Vec<String> = r.last().unwrap().rows.iter().map(|r| r.iter().map(|v| i.text(v).unwrap()).collect::<Vec<_>>().join("|")).collect();
    v.sort();
    v
}

#[test]
fn totals_give_what_records_give() {
    let d = cfg();
    let at = address();
    let i = Interp::open(&d, &at).unwrap();
    i.call_export("Тест.Подготовить", vec![]).unwrap();
    let mut r = Rnd(0x5eed_1234_abcd);
    let n = Value::int;
    // ends of months come often: that is where an error hides
    let date = |r: &mut Rnd| { let (m, d) = (1 + r.to(8) as i64, r.to(5)); let m0 = make_date(2025, m, 1, 0, 0, 0); match d { 0 => m0, 1 => m0 - 1, 2 => m0 + DAY - 1, _ => m0 + r.to(28 * DAY as u64) as i64 } };
    let mut checks = 0;
    for round in 0..40 {
        for _ in 0..3 {
            let doc = 1 + r.to(12) as i64;
            if r.to(8) == 0 { i.call_export("Тест.Удалить", vec![n(doc)]).unwrap(); continue }
            let mut rows = vec![];
            for _ in 0..r.to(5) {
                let at = date(&mut r);
                rows.push(put(vec![("Период", Value::Date(at)), ("Товар", n(1 + r.to(3) as i64)), ("Склад", n(1 + r.to(2) as i64)), ("Вид", n(r.to(2) as i64)), ("Количество", n(1 + r.to(4) as i64)), ("Активность", Value::Bool(r.to(6) > 0))]));
            }
            i.call_export("Тест.Двигать", vec![n(doc), Value::Obj(Rc::new(Obj::Array(RefCell::new(rows)))), Value::Bool(r.to(3) > 0)]).unwrap();
        }
        let (a, b) = (date(&mut r), date(&mut r));
        let docs = i.query("ВЫБРАТЬ Д.Ссылка ИЗ Документ.Приход КАК Д", &Rc::new(Obj::Struct(Default::default()))).unwrap().pop().unwrap().rows;
        let moment = Value::Obj(Rc::new(Obj::Moment(b, docs[r.to(docs.len() as u64) as usize][0].clone())));
        let bound = |v: Value, with: bool| Value::Obj(Rc::new(Obj::Bound(v, with)));
        let p = put(vec![("А", Value::Date(a.min(b))), ("Б", Value::Date(a.max(b))), ("М", moment.clone()), ("ГВ", bound(Value::Date(b), true)), ("ГИ", bound(Value::Date(b), false)), ("ГМ", bound(moment, true)), ("Т", ask_ref(&i, "Т1")), ("С", i.query("ВЫБРАТЬ С.Ссылка ИЗ Справочник.Склады КАК С ГДЕ С.Наименование = \"С1\"", &Rc::new(Obj::Struct(Default::default()))).unwrap()[0].rows[0][0].clone()),
            ("СТ", Value::Obj(Rc::new(Obj::Array(RefCell::new(vec![ask_ref(&i, "Т1"), ask_ref(&i, "Т3")])))))]);
        for text in [
            "ВЫБРАТЬ О.Период, О.Товар, О.КоличествоРасход ИЗ РегистрНакопления.Остатки.Обороты(&А, &Б, ЧАС, Склад = &С И Товар В (&СТ)) КАК О", "ВЫБРАТЬ О.Период, О.Склад, О.КоличествоОборот ИЗ РегистрНакопления.Продано.Обороты(&А, , НЕДЕЛЯ, Товар = &Т) КАК О",
            "ВЫБРАТЬ О.Товар, О.КоличествоОборот ИЗ РегистрНакопления.Продано.Обороты(, &ГВ, , Склад = &С ИЛИ Товар = &Т) КАК О", "ВЫБРАТЬ О.Склад, О.КоличествоОстаток ИЗ РегистрНакопления.Остатки.Остатки(&Б, Товар В (&СТ)) КАК О",
            "ВЫБРАТЬ О.Товар, О.Склад, О.КоличествоОстаток ИЗ РегистрНакопления.Остатки.Остатки КАК О", "ВЫБРАТЬ О.Товар, О.КоличествоОстаток ИЗ РегистрНакопления.Остатки.Остатки(&А, Склад.Наименование = \"С1\") КАК О",
            "ВЫБРАТЬ О.КоличествоОстаток ИЗ РегистрНакопления.Остатки.Остатки(&М, Товар = &Т) КАК О", "ВЫБРАТЬ О.Товар, О.КоличествоОстаток ИЗ РегистрНакопления.Остатки.Остатки(&ГВ) КАК О",
            "ВЫБРАТЬ О.Товар, О.КоличествоОстаток ИЗ РегистрНакопления.Остатки.Остатки(&ГИ) КАК О", "ВЫБРАТЬ О.Товар, О.КоличествоОстаток ИЗ РегистрНакопления.Остатки.Остатки(&ГМ) КАК О",
            "ВЫБРАТЬ О.Товар, О.КоличествоОстаток ИЗ РегистрНакопления.Остатки.Остатки(НАЧАЛОПЕРИОДА(&А, КВАРТАЛ)) КАК О",
            "ВЫБРАТЬ О.Товар, О.КоличествоОборот, О.КоличествоПриход, О.КоличествоРасход ИЗ РегистрНакопления.Остатки.Обороты(&А, &Б) КАК О", "ВЫБРАТЬ О.Склад, О.КоличествоРасход ИЗ РегистрНакопления.Остатки.Обороты(, &ГМ) КАК О",
            "ВЫБРАТЬ О.Период, О.Товар, О.КоличествоПриход ИЗ РегистрНакопления.Остатки.Обороты(&А, , МЕСЯЦ) КАК О", "ВЫБРАТЬ О.Период, О.КоличествоПриход ИЗ РегистрНакопления.Остатки.Обороты(&А, &Б, ДЕНЬ) КАК О",
            "ВЫБРАТЬ О.Период, О.Товар, О.КоличествоОборот ИЗ РегистрНакопления.Продано.Обороты(&А, &Б, КВАРТАЛ) КАК О", "ВЫБРАТЬ О.Товар, О.КоличествоОборот ИЗ РегистрНакопления.Продано.Обороты(ДАТАВРЕМЯ(2025, 2, 1), КОНЕЦПЕРИОДА(&Б, МЕСЯЦ)) КАК О",
            "ВЫБРАТЬ О.Товар, О.КоличествоОборот ИЗ РегистрНакопления.Продано.Обороты(&М) КАК О",
            "ВЫБРАТЬ Т.Код, О.Склад ИЗ Справочник.Товары КАК Т ЛЕВОЕ СОЕДИНЕНИЕ РегистрНакопления.Продано.Обороты(, , , Склад = &С) КАК О ПО Т.Ссылка = О.Товар ГДЕ О.Товар ЕСТЬ NULL", "ВЫБРАТЬ КОЛИЧЕСТВО(*) ИЗ Справочник.Товары КАК Т ЛЕВОЕ СОЕДИНЕНИЕ РегистрНакопления.Остатки.Обороты КАК О ПО Т.Ссылка = О.Товар ГДЕ О.Товар ЕСТЬ NULL",
            "ВЫБРАТЬ О.Товар, СУММА(О.КоличествоОборот), КОЛИЧЕСТВО(*) ИЗ РегистрНакопления.Продано.Обороты(&А, &Б) КАК О СГРУППИРОВАТЬ ПО О.Товар", "ВЫБРАТЬ О.Товар, КОЛИЧЕСТВО(*) ИЗ РегистрНакопления.Остатки.Обороты(&А, &Б, МЕСЯЦ) КАК О СГРУППИРОВАТЬ ПО О.Товар",
            "ВЫБРАТЬ О.Товар, О.КоличествоНачальныйОстаток, О.КоличествоПриход, О.КоличествоРасход, О.КоличествоКонечныйОстаток ИЗ РегистрНакопления.Остатки.ОстаткиИОбороты(&А, &Б) КАК О",
            "ВЫБРАТЬ О.Товар, О.КоличествоНачальныйОстаток, О.КоличествоОборот, О.КоличествоКонечныйОстаток ИЗ РегистрНакопления.Остатки.ОстаткиИОбороты(&А, &ГМ, , , Склад.Наименование = \"С2\") КАК О",
            "ВЫБРАТЬ О.Товар, О.КоличествоНачальныйОстаток, О.КоличествоКонечныйОстаток ИЗ РегистрНакопления.Остатки.ОстаткиИОбороты(&М, ) КАК О",
            "ВЫБРАТЬ О.Период, О.Товар, О.КоличествоНачальныйОстаток, О.КоличествоПриход, О.КоличествоКонечныйОстаток ИЗ РегистрНакопления.Остатки.ОстаткиИОбороты(&А, &Б, МЕСЯЦ) КАК О",
            "ВЫБРАТЬ О.Период, О.Товар, О.КоличествоНачальныйОстаток, О.КоличествоПриход, О.КоличествоКонечныйОстаток ИЗ РегистрНакопления.Остатки.ОстаткиИОбороты(&А, &Б, ДЕНЬ) КАК О",
            "ВЫБРАТЬ О.Регистратор, О.Товар, О.КоличествоНачальныйОстаток, О.КоличествоРасход, О.КоличествоКонечныйОстаток ИЗ РегистрНакопления.Остатки.ОстаткиИОбороты(&А, &Б, РЕГИСТРАТОР, Движения) КАК О",
            "ВЫБРАТЬ О.ПериодМесяц, О.ПериодДень, О.Товар, О.КоличествоНачальныйОстаток, О.КоличествоКонечныйОстаток ИЗ РегистрНакопления.Остатки.ОстаткиИОбороты(&А, &Б, АВТО) КАК О",
        ] {
            i.db.plain.set(true);
            let want = ask(&i, text, &p);
            i.db.plain.set(false);
            i.db.columns.set(Some(false));
            let span = format!("round {round}, {} – {}: {text}", registr::value::date_text(a.min(b), "dd.MM.yyyy HH:mm:ss"), registr::value::date_text(a.max(b), "dd.MM.yyyy HH:mm:ss"));
            assert_eq!(ask(&i, text, &p), want, "{span}");
            i.db.columns.set(Some(true));
            assert_eq!(ask(&i, text, &p), want, "by columns, {span}");
            checks += want.len();
        }
    }
    assert!(i.db.is_pg() || registr::columns::reads() > 400, "{}", registr::columns::reads());
    i.db.columns.set(Some(false));
    assert!(checks > 1500, "{checks}");
    // the totals are what is read, and they can be counted anew
    let all = "ВЫБРАТЬ О.Товар, О.Склад, О.КоличествоОстаток ИЗ РегистрНакопления.Остатки.Остатки КАК О";
    let none = put(vec![]);
    let was = ask(&i, all, &none);
    let t = registr::totals::table(i.cfg.objects.iter().find(|o| o.name == "Остатки").unwrap());
    let count = |i: &Interp| format!("{:?}", i.db.rows(&format!("SELECT COUNT(*) FROM \"{t}\""), &[]).unwrap());
    let n = count(&i);
    i.db.run(&format!("UPDATE \"{t}\" SET \"Количество\" = dec_add(\"Количество\", 1000)"), &[]).unwrap();
    assert_ne!(ask(&i, all, &none), was);
    i.call_export("Тест.Пересчитать", vec![]).unwrap();
    assert_eq!((ask(&i, all, &none), count(&i)), (was, n));
    let _ = std::fs::remove_dir_all(d);
}
const ENTRIES: &str = bsl_text!(
    r#"
    |
    |Процедура Подготовить() Экспорт
    |  Для К = 1 По 3 Цикл Клиент("К" + К); КонецЦикла;
    |  Для К = 1 По 8 Цикл
    |    Д = Документы.Операция.СоздатьДокумент();
    |    Д.Дата = '20250101' + К;
    |    Д.Записать();
    |  КонецЦикла;
    |КонецПроцедуры
    |Процедура Субконто(Значения, Счет, Номер)
    |  Если Номер = 0 Тогда Возврат; КонецЕсли;
    |  Для Каждого С Из Счет.ВидыСубконто Цикл
    |    Если С.ВидСубконто = ПланыВидовХарактеристик.ВидыСубконто.Контрагенты Тогда Значения.Вставить(С.ВидСубконто, Справочники.Клиенты.НайтиПоНаименованию("К" + Номер)); КонецЕсли;
    |  КонецЦикла;
    |КонецПроцедуры
    |Процедура Двигать(НомерДокумента, Строки, Замещать) Экспорт
    |  В = Документы.Операция.Выбрать();
    |  Для К = 1 По НомерДокумента Цикл В.Следующий(); КонецЦикла;
    |  Н = РегистрыБухгалтерии.Проводки.СоздатьНаборЗаписей();
    |  Н.Отбор.Регистратор.Установить(В.Ссылка);
    |  П = РегистрыБухгалтерии.Простой.СоздатьНаборЗаписей();
    |  П.Отбор.Регистратор.Установить(В.Ссылка);
    |  Для Каждого С Из Строки Цикл
    |    З = Н.Добавить();
    |    З.Период = С.Период;
    |    З.СчетДт = ПланыСчетов.Основной.НайтиПоКоду(С.Дебет);
    |    З.СчетКт = ПланыСчетов.Основной.НайтиПоКоду(С.Кредит);
    |    Субконто(З.СубконтоДт, З.СчетДт, С.КлиентДт);
    |    Субконто(З.СубконтоКт, З.СчетКт, С.КлиентКт);
    |    З.Сумма = С.Сумма;
    |    З.КоличествоДт = С.Сумма * 2;
    |    З.КоличествоКт = С.Сумма * 3;
    |    З.Филиал = "Ф" + С.Филиал;
    |    З.ВалютаДт = ?(С.Сумма > 2, "USD", "UZS");
    |    З.ВалютаКт = ?(С.Сумма > 3, "USD", "UZS");
    |    З.Активность = С.Активность;
    |    Если С.Сумма > 1 Тогда
    |      З = ?(С.КлиентДт > 1, П.ДобавитьДебет(), П.ДобавитьКредит());
    |      З.Период = С.Период;
    |      З.Счет = ПланыСчетов.Основной.НайтиПоКоду(С.Дебет);
    |      Субконто(З.Субконто, З.Счет, С.КлиентКт);
    |      З.Сумма = С.Сумма;
    |      З.Активность = С.Активность;
    |    КонецЕсли;
    |  КонецЦикла;
    |  Н.Записать(Замещать);
    |  П.Записать(Замещать);
    |КонецПроцедуры
    |Процедура Пересчитать() Экспорт
    |  РегистрыБухгалтерии.Проводки.ПересчитатьИтоги();
    |КонецПроцедуры
    |Процедура Клиенты() Экспорт
    |  Для К = 4 По 500 Цикл Клиент("К" + К); КонецЦикла;
    |КонецПроцедуры
    |
    "#
);
fn ledger_cfg(n: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("registr-totals-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/kinds"), &d);
    let p = d.join("CommonModules/Виды/Ext/Module.bsl");
    let t = std::fs::read_to_string(&p).unwrap();
    std::fs::write(p, t + ENTRIES).unwrap();
    d
}
#[test]
fn accounting_totals_give_what_records_give() {
    let d = ledger_cfg("ledger");
    let i = Interp::open(&d, &address()).unwrap();
    i.call_export("Виды.Подготовить", vec![]).unwrap();
    let mut r = Rnd(0xacc0_0517);
    let n = Value::int;
    let date = |r: &mut Rnd| { let (m, d) = (1 + r.to(8) as i64, r.to(5)); let m0 = make_date(2025, m, 1, 0, 0, 0); match d { 0 => m0, 1 => m0 - 1, 2 => m0 + DAY - 1, _ => m0 + r.to(28 * DAY as u64) as i64 } };
    let codes = ["10", "50", "60", "62", "62.02", "80", "90"];
    let kind = "ЗНАЧЕНИЕ(ПланВидовХарактеристик.ВидыСубконто.Контрагенты)";
    let (mut checks, mut fast) = (0, 0);
    for round in 0..40 {
        for _ in 0..3 {
            let doc = 1 + r.to(8) as i64;
            let mut rows = vec![];
            for _ in 0..r.to(6) {
                let at = date(&mut r);
                let mut code = || Value::Str(codes[r.to(7) as usize].into());
                let (a, b) = (code(), code());
                rows.push(put(vec![("Период", Value::Date(at)), ("Дебет", a), ("Кредит", b), ("КлиентДт", n(r.to(4) as i64)), ("КлиентКт", n(r.to(4) as i64)), ("Сумма", n(1 + r.to(4) as i64)), ("Филиал", n(r.to(2) as i64)), ("Активность", Value::Bool(r.to(6) > 0))]));
            }
            i.call_export("Виды.Двигать", vec![n(doc), Value::Obj(Rc::new(Obj::Array(RefCell::new(rows)))), Value::Bool(r.to(3) > 0)]).unwrap();
        }
        let (a, b) = (date(&mut r), date(&mut r));
        let docs = i.query("ВЫБРАТЬ Д.Ссылка ИЗ Документ.Операция КАК Д", &Rc::new(Obj::Struct(Default::default()))).unwrap().pop().unwrap().rows;
        let moment = Value::Obj(Rc::new(Obj::Moment(b, docs[r.to(docs.len() as u64) as usize][0].clone())));
        let bound = |v: Value, with: bool| Value::Obj(Rc::new(Obj::Bound(v, with)));
        let p = put(vec![("А", Value::Date(a.min(b))), ("Б", Value::Date(a.max(b))), ("М", moment.clone()), ("ГВ", bound(Value::Date(b), true)), ("ГИ", bound(Value::Date(b), false)), ("ГМ", bound(moment, true))]);
        let rest = "О.СуммаОстаток, О.СуммаОстатокДт, О.СуммаОстатокКт";
        let wide = "О.СуммаРазвернутыйОстатокДт, О.СуммаРазвернутыйОстатокКт";
        let turn = "О.СуммаОборот, О.СуммаОборотДт, О.СуммаОборотКт";
        let both = "О.СуммаНачальныйОстаток, О.СуммаНачальныйОстатокДт, О.СуммаНачальныйОстатокКт, О.СуммаОборотДт, О.СуммаОборотКт, О.СуммаКонечныйОстатокДт, О.СуммаКонечныйОстатокКт";
        let unfolded = "О.СуммаНачальныйРазвернутыйОстатокДт, О.СуммаНачальныйРазвернутыйОстатокКт, О.СуммаКонечныйРазвернутыйОстатокДт, О.СуммаКонечныйРазвернутыйОстатокКт";
        for reg in ["Проводки", "Простой"] {
            // a balance at an edge of a period is that of Остатки at the same moment, and the turnover is that of the same table without periods
            for (keys, sub) in [("О.Счет", ""), ("О.Субконто1", kind), ("О.Филиал", ""), ("О.Счет, О.Субконто1", kind), ("\"\"", "")] {
                if reg == "Простой" && keys == "О.Филиал" { continue }
                let (from, to) = (a.min(b), a.max(b));
                let per = ["МЕСЯЦ", "ДЕНЬ", "НЕДЕЛЯ", "КВАРТАЛ"][r.to(4) as usize];
                let one = |text: &str, p: &Value| -> std::collections::BTreeMap<String, Vec<Value>> {
                    let Value::Obj(p) = p else { unreachable!() };
                    let n = keys.split(',').count();
                    i.query(text, p).unwrap_or_else(|x| panic!("{}\n{text}", x.text)).pop().unwrap().rows.into_iter().map(|r| (r[..n].iter().map(|v| if let Value::Null = v { "NULL".into() } else { i.text(v).unwrap() }).collect::<Vec<_>>().join("|"), r[n..].to_vec())).collect()
                };
                let parts = |s: &str| format!("О.Сумма{s}ОстатокДт, О.Сумма{s}ОстатокКт, О.Сумма{s}РазвернутыйОстатокДт, О.Сумма{s}РазвернутыйОстатокКт");
                let Value::Obj(all) = &p else { unreachable!() };
                let mut starts: Vec<i64> = i.query(&format!("ВЫБРАТЬ РАЗЛИЧНЫЕ О.Период ИЗ РегистрБухгалтерии.{reg}.ОстаткиИОбороты(&А, &Б, {per}, , , {sub}) КАК О"), all).unwrap().pop().unwrap().rows.iter().map(|r| if let Value::Date(d) = r[0] { d } else { panic!() }).collect();
                starts.sort();
                for d in starts {
                    let end = registr::value::next_period(d, &per.to_lowercase()).unwrap().min(to + 1);
                    let q = put(vec![("А", Value::Date(from)), ("Б", Value::Date(to)), ("П", Value::Date(d)), ("Н", Value::Date(d.max(from))), ("К", Value::Date(end)), ("КО", Value::Date(end - 1))]);
                    let have = one(&format!("ВЫБРАТЬ {keys}, {}, {}, О.СуммаОборотДт, О.СуммаОборотКт ИЗ РегистрБухгалтерии.{reg}.ОстаткиИОбороты(&А, &Б, {per}, , , {sub}) КАК О ГДЕ О.Период = &П", parts("Начальный"), parts("Конечный")), &q);
                    let rest = |at: &str| one(&format!("ВЫБРАТЬ {keys}, {} ИЗ РегистрБухгалтерии.{reg}.Остатки(&{at}, , {sub}) КАК О", parts("")), &q);
                    let turns = one(&format!("ВЫБРАТЬ {keys}, О.СуммаОборотДт, О.СуммаОборотКт ИЗ РегистрБухгалтерии.{reg}.ОстаткиИОбороты(&Н, &КО, , , , {sub}) КАК О"), &q);
                    let (open, close) = (rest("Н"), rest("К"));
                    // every key that moves in the period has a row
                    for (k, _) in turns.iter().filter(|t| t.1.iter().any(|v| v.text() != "0")) { assert!(have.contains_key(k), "{reg} {keys} {per}: {k}") }
                    for (k, v) in &have {
                        let zero = |m: &std::collections::BTreeMap<String, Vec<Value>>, n: usize| m.get(k).cloned().unwrap_or(vec![Value::int(0); n]);
                        let want = [zero(&open, 4), zero(&close, 4), zero(&turns, 2)].concat();
                        assert_eq!(v.iter().map(|v| v.text()).collect::<Vec<_>>(), want.iter().map(|v| v.text()).collect::<Vec<_>>(), "round {round}, {reg}, {keys}, {per} from {}: {k}", registr::value::date_text(d, "dd.MM.yyyy"));
                        checks += 1;
                    }
                }
            }
            let mut texts = vec![
                format!("ВЫБРАТЬ О.Счет, {rest}, {wide} ИЗ РегистрБухгалтерии.{reg}.Остатки КАК О"),
                format!("ВЫБРАТЬ О.Счет, О.Субконто1, О.Субконто2, {rest}, {wide} ИЗ РегистрБухгалтерии.{reg}.Остатки(&А) КАК О"),
                format!("ВЫБРАТЬ О.Счет, {rest} ИЗ РегистрБухгалтерии.{reg}.Остатки(&М) КАК О"),
                format!("ВЫБРАТЬ О.Счет, {rest} ИЗ РегистрБухгалтерии.{reg}.Остатки(&ГВ) КАК О"),
                format!("ВЫБРАТЬ О.Счет, {rest} ИЗ РегистрБухгалтерии.{reg}.Остатки(&ГИ) КАК О"),
                format!("ВЫБРАТЬ О.Счет, {rest} ИЗ РегистрБухгалтерии.{reg}.Остатки(&ГМ, Счет.Код <> \"50\") КАК О"),
                format!("ВЫБРАТЬ О.Субконто1, {rest} ИЗ РегистрБухгалтерии.{reg}.Остатки(&Б, Счет В ИЕРАРХИИ (ЗНАЧЕНИЕ(ПланСчетов.Основной.Покупатели)), {kind}, Субконто1.Наименование <> \"К2\") КАК О"),
                format!("ВЫБРАТЬ О.Счет, О.Субконто1, {turn} ИЗ РегистрБухгалтерии.{reg}.Обороты(&А, &Б) КАК О"),
                format!("ВЫБРАТЬ О.Период, О.Счет, {turn} ИЗ РегистрБухгалтерии.{reg}.Обороты(&А, &Б, МЕСЯЦ) КАК О"),
                format!("ВЫБРАТЬ О.Период, О.Счет, {turn} ИЗ РегистрБухгалтерии.{reg}.Обороты(&А, &ГМ, ДЕНЬ, Счет.Код = \"62\") КАК О"),
                format!("ВЫБРАТЬ О.Регистратор, О.Счет, {turn} ИЗ РегистрБухгалтерии.{reg}.Обороты(, &Б, РЕГИСТРАТОР) КАК О"),
                format!("ВЫБРАТЬ О.Субконто1, {turn} ИЗ РегистрБухгалтерии.{reg}.Обороты(&М, , КВАРТАЛ, , {kind}) КАК О"),
                format!("ВЫБРАТЬ О.Счет, О.Субконто1, {both} ИЗ РегистрБухгалтерии.{reg}.ОстаткиИОбороты(&А, &Б) КАК О"),
                format!("ВЫБРАТЬ О.Счет, {both} ИЗ РегистрБухгалтерии.{reg}.ОстаткиИОбороты(&А, &ГМ, , , Счет.Код <> \"80\") КАК О"),
                format!("ВЫБРАТЬ О.Счет, {both} ИЗ РегистрБухгалтерии.{reg}.ОстаткиИОбороты(&М, ) КАК О"),
                format!("ВЫБРАТЬ О.Счет, {both} ИЗ РегистрБухгалтерии.{reg}.ОстаткиИОбороты(, &ГИ) КАК О"),
                format!("ВЫБРАТЬ О.Период, О.Счет, О.Субконто1, {both} ИЗ РегистрБухгалтерии.{reg}.ОстаткиИОбороты(&А, &Б, МЕСЯЦ) КАК О"),
                format!("ВЫБРАТЬ О.Период, О.Счет, {both}, {unfolded} ИЗ РегистрБухгалтерии.{reg}.ОстаткиИОбороты(&А, &ГМ, КВАРТАЛ, ДвиженияИГраницыПериода) КАК О"),
                format!("ВЫБРАТЬ О.Период, О.Счет, {both}, {unfolded} ИЗ РегистрБухгалтерии.{reg}.ОстаткиИОбороты(&ГИ, , ДЕНЬ, Движения, Счет.Код <> \"80\") КАК О"),
                format!("ВЫБРАТЬ О.Период, {both}, {unfolded} ИЗ РегистрБухгалтерии.{reg}.ОстаткиИОбороты(, &Б, МЕСЯЦ) КАК О"),
                format!("ВЫБРАТЬ О.Период, О.Субконто1, {both} ИЗ РегистрБухгалтерии.{reg}.ОстаткиИОбороты(&А, &Б, МЕСЯЦ, , , {kind}, Субконто1.Наименование <> \"К2\") КАК О"),
                format!("ВЫБРАТЬ О.Период, О.Регистратор, О.Счет, {both} ИЗ РегистрБухгалтерии.{reg}.ОстаткиИОбороты(&А, &Б, РЕГИСТРАТОР) КАК О"),
                format!("ВЫБРАТЬ О.ПериодМесяц, О.ПериодДень, О.Регистратор, {both} ИЗ РегистрБухгалтерии.{reg}.ОстаткиИОбороты(&М, , АВТО) КАК О"),
                format!("ВЫБРАТЬ О.ПериодГод, О.ПериодМесяц, О.Счет, {both} ИЗ РегистрБухгалтерии.{reg}.ОстаткиИОбороты(&А, &ГВ, АВТО, Движения) КАК О"),
            ];
            if reg == "Проводки" { texts.extend([
                format!("ВЫБРАТЬ О.Счет, О.Филиал, О.Валюта, О.Субконто1, {rest}, О.КоличествоОстаток, О.КоличествоОстатокКт ИЗ РегистрБухгалтерии.Проводки.Остатки(&А, , , Филиал = \"Ф1\") КАК О"),
                format!("ВЫБРАТЬ О.Счет, О.Валюта, О.КоличествоОборотДт, О.КоличествоОборотКт, {turn} ИЗ РегистрБухгалтерии.Проводки.Обороты(&А, , ГОД, , , Валюта = \"USD\") КАК О"),
                format!("ВЫБРАТЬ О.Счет, О.КорСчет, О.КорСубконто1, О.КорВалюта, О.КоличествоКорОборотДт, {turn} ИЗ РегистрБухгалтерии.Проводки.Обороты(&А, &Б) КАК О"),
                format!("ВЫБРАТЬ О.Счет, {turn} ИЗ РегистрБухгалтерии.Проводки.Обороты(&А, &Б, , , , , КорСчет.Код = \"62\") КАК О"),
                format!("ВЫБРАТЬ О.Счет, {turn} ИЗ РегистрБухгалтерии.Проводки.Обороты(&А, &Б, , , , , , {kind}) КАК О"),
                "ВЫБРАТЬ О.СчетДт, О.СчетКт, О.СуммаОборот ИЗ РегистрБухгалтерии.Проводки.ОборотыДтКт(&А, &Б) КАК О".into(),
                "ВЫБРАТЬ О.Период, О.СчетДт, О.ВалютаКт, О.СуммаОборот, О.КоличествоОборотКт ИЗ РегистрБухгалтерии.Проводки.ОборотыДтКт(, &Б, МЕСЯЦ, СчетКт.Код <> \"50\") КАК О".into(),
                "ВЫБРАТЬ О.Счет, О.КорСчет, О.СуммаОборотДт, О.СуммаОборотКт ИЗ РегистрБухгалтерии.Проводки.Обороты(&А, , МЕСЯЦ, Субконто1.Наименование = \"К1\") КАК О".into(),
                "ВЫБРАТЬ О.Период, О.Счет, О.КорСчет, О.КорВалюта, О.КоличествоКорОборотДт, О.СуммаОборотДт, О.СуммаОборотКт ИЗ РегистрБухгалтерии.Проводки.Обороты(&А, , МЕСЯЦ) КАК О".into(),
                "ВЫБРАТЬ О.СчетДт, О.СчетКт, О.СубконтоДт1, О.СуммаОборот ИЗ РегистрБухгалтерии.Проводки.ОборотыДтКт(&А, &Б) КАК О".into(),
            ]) }
            for text in &texts {
                i.db.plain.set(true);
                let want = ask(&i, text, &p);
                i.db.plain.set(false);
                assert_eq!(ask(&i, text, &p), want, "round {round}, {} – {}: {text}", registr::value::date_text(a.min(b), "dd.MM.yyyy HH:mm:ss"), registr::value::date_text(a.max(b), "dd.MM.yyyy HH:mm:ss"));
                checks += want.len();
            }
        }
        // the totals are what is read: when they lie, the turnovers do, too
        if round % 5 != 4 { continue }
        let all = put(vec![]);
        for ((t, pairs), field) in registr::totals::tables(i.cfg.objects.iter().find(|o| o.name == "Проводки").unwrap()).into_iter().zip(["Субконто1", "КорСчет"]) {
            let text = format!("ВЫБРАТЬ О.Счет, О.{field}, О.СуммаОборотДт ИЗ РегистрБухгалтерии.Проводки.Обороты КАК О");
            let was = ask(&i, &text, &all);
            assert!(!was.is_empty());
            let count = || format!("{:?}", i.db.rows(&format!("SELECT COUNT(*) FROM \"{t}\""), &[]).unwrap());
            let rows = count();
            i.db.run(&format!("UPDATE \"{t}\" SET \"Сумма\" = dec_add(\"Сумма\", 1000)"), &[]).unwrap();
            assert_ne!(ask(&i, &text, &all), was, "{pairs}");
            i.call_export("Виды.Пересчитать", vec![]).unwrap();
            // counted anew there are as many rows as were kept by the writes
            assert_eq!((ask(&i, &text, &all), count()), (was, rows));
            fast += 1;
        }
    }
    assert!(checks > 5000 && fast > 2, "{checks} {fast}");
    let _ = std::fs::remove_dir_all(d);
}
fn ask_ref(i: &Interp, name: &str) -> Value { i.query(&format!("ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Товары КАК Т ГДЕ Т.Наименование = \"{name}\""), &Rc::new(Obj::Struct(Default::default()))).unwrap()[0].rows[0][0].clone() }
/// A copy by columns sees what another connection has written and nothing of what was rolled back.
#[test]
fn columns_follow_the_records() {
    if std::env::var_os("REGISTR_PG").is_some() { return }
    let d = cfg();
    let file = d.join("base.db").to_string_lossy().into_owned();
    let i = Interp::open(&d, &file).unwrap();
    i.call_export("Тест.Подготовить", vec![]).unwrap();
    let row = |count: i64| Value::Obj(Rc::new(Obj::Array(RefCell::new(vec![put(vec![("Период", Value::Date(make_date(2025, 3, 5, 0, 0, 0))), ("Товар", Value::int(1)), ("Склад", Value::int(1)), ("Вид", Value::int(0)), ("Количество", Value::int(count)), ("Активность", Value::Bool(true))])]))));
    let other = Interp::open(&d, &file).unwrap();
    let text = "ВЫБРАТЬ О.КоличествоПриход ИЗ РегистрНакопления.Остатки.Обороты(, , ДЕНЬ) КАК О";
    let see = |i: &Interp| { i.db.columns.set(Some(true)); let n = registr::columns::reads(); let r = ask(i, text, &put(vec![])); assert!(registr::columns::reads() > n); r };
    assert!(see(&i).is_empty());
    i.call_export("Тест.Двигать", vec![Value::int(1), row(5), Value::Bool(true)]).unwrap();
    assert_eq!((see(&i), see(&other)), (vec!["5".to_string()], vec!["5".to_string()]));
    i.db.begin().unwrap();
    i.call_export("Тест.Двигать", vec![Value::int(1), row(7), Value::Bool(true)]).unwrap();
    assert_eq!((see(&i), see(&other), see(&i)), (vec!["7".to_string()], vec!["5".to_string()], vec!["7".to_string()]));
    i.db.rollback().unwrap();
    assert_eq!((see(&i), see(&other)), (vec!["5".to_string()], vec!["5".to_string()]));

    // many months at once are read by several threads, each counting the values in its own way
    let rows: Vec<Value> = (0..600i64).map(|k| put(vec![("Период", Value::Date(make_date(2024, 1 + k % 12, 1 + k % 28, 0, 0, 0))), ("Товар", Value::int(k * 7 % 23)), ("Склад", Value::int(k % 3)), ("Вид", Value::int(k % 2)), ("Количество", Value::int(k)), ("Активность", Value::Bool(true))])).collect();
    i.call_export("Тест.Двигать", vec![Value::int(2), Value::Obj(Rc::new(Obj::Array(RefCell::new(rows)))), Value::Bool(true)]).unwrap();
    let both = |text: &str| { let get = |on: bool| { i.db.columns.set(Some(on)); let n = registr::columns::reads(); let r = ask(&i, text, &put(vec![])); assert!(!on || registr::columns::reads() > n, "{text}"); r }; let r = get(true); assert_eq!(r, get(false), "{text}"); r };
    let all = both("ВЫБРАТЬ О.Период, О.Товар, О.Склад, О.КоличествоПриход, О.КоличествоРасход ИЗ РегистрНакопления.Остатки.Обороты(, , Месяц) КАК О");
    assert!(all.len() > 40, "{}: {all:?}", all.len());

    // a report that only adds up does not ask for months, and the sums are the same
    let months = "ВЫБРАТЬ О.Период КАК М, О.Товар КАК Т, О.КоличествоПриход КАК К ИЗ РегистрНакопления.Остатки.Обороты(, , Месяц) КАК О";
    for inner in [months.to_string(), format!("{months} ОБЪЕДИНИТЬ ВСЕ {months}"), format!("{months} ОБЪЕДИНИТЬ {months}"), months.replace("ВЫБРАТЬ", "ВЫБРАТЬ РАЗЛИЧНЫЕ"), format!("{months} ГДЕ О.Период > ДАТАВРЕМЯ(2024, 5, 1)"), "ВЫБРАТЬ О.Товар КАК Т, МАКСИМУМ(О.КоличествоПриход) КАК К ИЗ РегистрНакопления.Остатки.Обороты(, , Месяц) КАК О СГРУППИРОВАТЬ ПО О.Товар".into()] {
        let text = |name: &str| format!("ВЫБРАТЬ {name}.Т, СУММА({name}.К) ИЗ ({inner}) КАК {name} СГРУППИРОВАТЬ ПО {name}.Т");
        assert_eq!(both(&text("НаборДанныхКомпоновки")), both(&text("Х")), "{inner}");
    }
    let _ = std::fs::remove_dir_all(d);
}
/// `cargo test --release --test totals -- --ignored --nocapture`: a million records over three years, 500 goods in 2 warehouses.
#[test]
#[ignore]
fn a_million_records() {
    let d = cfg();
    let file = d.join("base.db");
    let i = Interp::open(&d, &if std::env::var_os("REGISTR_PG").is_some() { address() } else { file.to_string_lossy().into_owned() }).unwrap();
    i.call_export("Тест.Подготовить", vec![]).unwrap();
    i.db.begin().unwrap();
    i.call_export("Тест.Товары", vec![]).unwrap();
    i.db.commit().unwrap();
    let from = make_date(2023, 1, 1, 9, 0, 0);
    i.db.run(&format!("INSERT INTO \"РегистрНакопления_Остатки\"(\"Период\",\"Регистратор\",\"НомерСтроки\",\"Активность\",\"ВидДвижения\",\"Товар\",\"Склад\",\"Количество\") WITH RECURSIVE n(k) AS (SELECT 0 UNION ALL SELECT k + 1 FROM n WHERE k < 999) SELECT {from} + k * {DAY}, (SELECT \"Ссылка\" FROM \"Документ_Приход\" LIMIT 1), 100 + k, TRUE, CASE WHEN k % 3 = 0 THEN 0 ELSE 1 END, t.\"Ссылка\", s.\"Ссылка\", CASE WHEN k % 3 = 0 THEN 7 ELSE 3 END FROM n, \"Справочник_Товары\" t, \"Справочник_Склады\" s"), &[]).unwrap();
    let t = std::time::Instant::now();
    i.call_export("Тест.Пересчитать", vec![]).unwrap();
    println!("building the totals: {:.2} s", t.elapsed().as_secs_f64());
    let p = put(vec![("Т", ask_ref(&i, "Т77")), ("Д", Value::Date(make_date(2025, 6, 15, 12, 0, 0))), ("Н", Value::Date(make_date(2025, 1, 1, 0, 0, 0))), ("К", Value::Date(make_date(2025, 8, 31, 23, 59, 59))), ("М", Value::Date(make_date(2025, 6, 1, 0, 0, 0)))]);
    for (name, text) in [
        ("balance of one item", "ВЫБРАТЬ О.КоличествоОстаток ИЗ РегистрНакопления.Остатки.Остатки(, Товар = &Т) КАК О"), ("balance of all", "ВЫБРАТЬ О.Товар, О.КоличествоОстаток ИЗ РегистрНакопления.Остатки.Остатки КАК О"),
        ("balance of all on a date", "ВЫБРАТЬ О.Товар, О.КоличествоОстаток ИЗ РегистрНакопления.Остатки.Остатки(&Д) КАК О"), ("turnovers of eight months", "ВЫБРАТЬ О.Товар, О.КоличествоРасход ИЗ РегистрНакопления.Остатки.Обороты(&Н, &К) КАК О"),
        ("by months", "ВЫБРАТЬ О.Период, О.Товар, О.КоличествоРасход ИЗ РегистрНакопления.Остатки.Обороты(&Н, &К, МЕСЯЦ) КАК О"), ("balance and turnovers", "ВЫБРАТЬ О.Товар, О.КоличествоНачальныйОстаток, О.КоличествоКонечныйОстаток ИЗ РегистрНакопления.Остатки.ОстаткиИОбороты(&Н, &К) КАК О"),
        ("balance by days of a month", "ВЫБРАТЬ О.Период, О.Товар, О.КоличествоКонечныйОстаток ИЗ РегистрНакопления.Остатки.ОстаткиИОбороты(&М, &Д, ДЕНЬ) КАК О"),
    ] { measure(&i, name, text, &p) }
    let rows: Vec<Value> = (0..200).map(|k| put(vec![("Период", Value::Date(make_date(2025, 9, 5, 0, 0, 0))), ("Товар", Value::int(1 + k % 400)), ("Склад", Value::int(1)), ("Вид", Value::int(1)), ("Количество", Value::int(1)), ("Активность", Value::Bool(true))])).collect();
    let t = std::time::Instant::now();
    i.call_export("Тест.Двигать", vec![Value::int(3), Value::Obj(Rc::new(Obj::Array(RefCell::new(rows)))), Value::Bool(true)]).unwrap();
    println!("two sets of 200 records written: {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    drop(i);
    let _ = std::fs::remove_dir_all(d);
}
fn measure(i: &Interp, name: &str, text: &str, p: &Value) {
    let (mut took, mut rows, mut first) = (vec![], vec![], 0.0);
    for (plain, columns) in [(true, false), (false, false), (false, true)] {
        i.db.plain.set(plain);
        i.db.columns.set(Some(columns));
        if columns { let t = std::time::Instant::now(); rows.push(ask(i, text, p)); first = t.elapsed().as_secs_f64() * 1000.0 }
        took.push((0..3).map(|_| { let t = std::time::Instant::now(); let r = ask(i, text, p); let e = t.elapsed().as_secs_f64() * 1000.0; rows.push(r); e }).fold(f64::MAX, f64::min));
    }
    assert!(rows.windows(2).all(|w| w[0] == w[1]), "{name}");
    println!("{name}: {:.1} ms, with totals {:.1} ms, by columns {:.1} ms (the first time {first:.0}), {} rows", took[0], took[1], took[2], rows[0].len());
}
/// A million entries over three years: eight accounts, 500 clients.
#[test]
#[ignore]
fn a_million_entries() {
    let d = ledger_cfg("entries");
    let file = d.join("base.db");
    let i = Interp::open(&d, &if std::env::var_os("REGISTR_PG").is_some() { address() } else { file.to_string_lossy().into_owned() }).unwrap();
    i.db.begin().unwrap();
    i.call_export("Виды.Подготовить", vec![]).unwrap();
    i.call_export("Виды.Клиенты", vec![]).unwrap();
    let from = make_date(2025, 1, 1, 9, 0, 0);
    let row = |k: i64| {
        // sales, payments, purchases, payments to suppliers
        let (a, b) = [("62", "90"), ("50", "62"), ("10", "60"), ("60", "50")][(k % 4) as usize];
        put(vec![("Период", Value::Date(from + k * 60)), ("Дебет", Value::Str(a.into())), ("Кредит", Value::Str(b.into())), ("КлиентДт", Value::int(1 + k / 4 * 7 % 500)), ("КлиентКт", Value::int(1 + k / 4 * 7 % 500)), ("Сумма", Value::int(1 + k % 90)), ("Филиал", Value::int(k % 2)), ("Активность", Value::Bool(true))])
    };
    i.call_export("Виды.Двигать", vec![Value::int(1), Value::Obj(Rc::new(Obj::Array(RefCell::new((0..4000).map(row).collect())))), Value::Bool(true)]).unwrap();
    // what the platform wrote is multiplied: the clients move, the days go on
    let m = i.cfg.objects.iter().find(|o| o.name == "Проводки").unwrap();
    let cols: Vec<String> = m.fields.iter().map(|f| format!("\"{}\"", f.name)).collect();
    let from: Vec<String> = m.fields.iter().map(|f| match f.low.as_str() { "период" => "r.\"Период\" + n.k * 378000".into(), "номерстроки" => "r.\"НомерСтроки\" + n.k * 4000".into(), _ => format!("r.\"{}\"", f.name) }).collect();
    i.db.run(&format!("INSERT INTO \"{0}\"({1}) WITH RECURSIVE n(k) AS (SELECT 1 UNION ALL SELECT k + 1 FROM n WHERE k < 249) SELECT {2} FROM \"{0}\" r CROSS JOIN n", m.table(), cols.join(","), from.join(",")), &[]).unwrap();
    i.db.commit().unwrap();
    let t = std::time::Instant::now();
    i.call_export("Виды.Пересчитать", vec![]).unwrap();
    println!("{} building the totals: {:.2} s", ask(&i, "ВЫБРАТЬ КОЛИЧЕСТВО(*) КАК Н, МАКСИМУМ(П.Период) КАК П ИЗ РегистрБухгалтерии.Проводки КАК П", &put(vec![]))[0], t.elapsed().as_secs_f64());
    let client = i.query("ВЫБРАТЬ К.Ссылка ИЗ Справочник.Клиенты КАК К ГДЕ К.Наименование = \"К78\"", &Rc::new(Obj::Struct(Default::default()))).unwrap()[0].rows[0][0].clone();
    let p = put(vec![("К", client), ("Д", Value::Date(make_date(2027, 6, 15, 12, 0, 0))), ("Н", Value::Date(make_date(2027, 1, 1, 0, 0, 0))), ("О", Value::Date(make_date(2027, 8, 31, 23, 59, 59)))]);
    for (name, text) in [
        ("balance of one client", "ВЫБРАТЬ О.Счет, О.СуммаОстаток ИЗ РегистрБухгалтерии.Проводки.Остатки(, Счет.Код = \"62\", ЗНАЧЕНИЕ(ПланВидовХарактеристик.ВидыСубконто.Контрагенты), Субконто1 = &К) КАК О"),
        ("balance of accounts", "ВЫБРАТЬ О.Счет, О.СуммаОстатокДт, О.СуммаОстатокКт ИЗ РегистрБухгалтерии.Проводки.Остатки КАК О"),
        ("balance of clients on a date", "ВЫБРАТЬ О.Счет, О.Субконто1, О.СуммаОстаток ИЗ РегистрБухгалтерии.Проводки.Остатки(&Д, , ЗНАЧЕНИЕ(ПланВидовХарактеристик.ВидыСубконто.Контрагенты)) КАК О"),
        ("trial balance of eight months", "ВЫБРАТЬ О.Счет, О.СуммаНачальныйОстатокДт, О.СуммаНачальныйОстатокКт, О.СуммаОборотДт, О.СуммаОборотКт, О.СуммаКонечныйОстатокДт, О.СуммаКонечныйОстатокКт ИЗ РегистрБухгалтерии.Проводки.ОстаткиИОбороты(&Н, &О) КАК О"),
        ("turnovers by months", "ВЫБРАТЬ О.Период, О.Счет, О.СуммаОборотДт, О.СуммаОборотКт ИЗ РегистрБухгалтерии.Проводки.Обороты(&Н, &О, МЕСЯЦ) КАК О"),
        ("balances by months", "ВЫБРАТЬ О.Период, О.Счет, О.СуммаНачальныйОстатокДт, О.СуммаОборотДт, О.СуммаКонечныйОстатокДт ИЗ РегистрБухгалтерии.Проводки.ОстаткиИОбороты(&Н, &О, МЕСЯЦ) КАК О"),
        ("unfolded balances by months", "ВЫБРАТЬ О.Период, О.Счет, О.СуммаНачальныйРазвернутыйОстатокДт, О.СуммаКонечныйРазвернутыйОстатокДт ИЗ РегистрБухгалтерии.Проводки.ОстаткиИОбороты(&Н, &О, МЕСЯЦ) КАК О"),
        ("with the other account", "ВЫБРАТЬ О.Счет, О.КорСчет, О.СуммаОборотДт, О.СуммаОборотКт ИЗ РегистрБухгалтерии.Проводки.Обороты(&Н, &О) КАК О"),
    ] { measure(&i, name, text, &p) }
    let rows: Vec<Value> = (0..200).map(row).collect();
    let t = std::time::Instant::now();
    i.call_export("Виды.Двигать", vec![Value::int(3), Value::Obj(Rc::new(Obj::Array(RefCell::new(rows)))), Value::Bool(true)]).unwrap();
    println!("two sets of 200 entries written: {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    drop(i);
    let _ = std::fs::remove_dir_all(d);
}
