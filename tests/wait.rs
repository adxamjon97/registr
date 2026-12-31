//! `Асинх`, `Ждать`, `Обещание` and the functions that answer later.
use andoza::bsl_text;
use registr::form::Ask;
use registr::interp::Interp;
use registr::value::Value;
use std::path::{Path, PathBuf};

struct Base(PathBuf, Interp);
impl Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(from: &Path, to: &Path) { std::fs::create_dir_all(to).unwrap(); for e in std::fs::read_dir(from).unwrap().flatten() { let t = to.join(e.file_name()); if e.path().is_dir() { copy(&e.path(), &t) } else { std::fs::copy(e.path(), t).unwrap(); } } }
/// A base whose module has these methods; `Сказать` keeps what is said.
fn base(code: &str) -> Base {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let d = std::env::temp_dir().join(format!("registr-wait-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cfg"), &d);
    let m = d.join("CommonModules/Код/Ext/Module.bsl");
    let old = std::fs::read_to_string(&m).unwrap();
    std::fs::write(&m, format!("{old}\n{code}")).unwrap();
    let i = Interp::open(&d, ":memory:").unwrap();
    Base(d, i)
}
impl Base {
    fn call(&self, name: &str) -> Result<Value, String> { self.1.call_export(&format!("Код.{name}"), vec![]).map_err(|x| x.to_string()) }
    fn said(&self) -> String { self.1.messages.borrow_mut().drain(..).map(|m| m.to_string()).collect::<Vec<_>>().join("|") }
    /// Answers the question that is open; its text.
    fn answer(&self, v: impl FnOnce(&Interp, &[(Value, String)]) -> Value) -> String {
        let a = self.1.asks.borrow_mut().remove(0);
        let (text, n, buttons) = match a { Ask::Question { text, title, buttons, notify } => (if text.is_empty() { title } else { text }, notify, buttons), Ask::Warning { text, notify, .. } => (text, notify, vec![]), Ask::Input(x, n) => (x.title.clone(), n, vec![]), Ask::Files(f, n) => (format!("{f:?}"), n, vec![]), _ => panic!("a question") };
        let r = self.1.notify(&n, v(&self.1, &buttons));
        if let Err(x) = r { return format!("! {x}") }
        text
    }
    fn press(&self, name: &str) -> String { self.answer(|_, b| b.iter().find(|b| b.1 == name).unwrap_or_else(|| panic!("no «{name}»")).0.clone()) }
}

#[test]
fn a_method_goes_on_from_its_place() {
    let b = base(bsl_text! {
        |
        |Асинх Процедура Пуск1() Экспорт
        |  Сообщить("начало");
        |  Всего = 0;
        |  Для Н = 1 По 2 Цикл
        |    Для Каждого Имя Из СтрРазделить("А,Б", ",") Цикл
        |      Ответ = Ждать ВопросАсинх(Имя + Н, РежимДиалогаВопрос.ДаНетОтмена);
        |      Если Ответ = КодВозвратаДиалога.Отмена Тогда Прервать КонецЕсли;
        |      Если Ответ = КодВозвратаДиалога.Нет Тогда Продолжить КонецЕсли;
        |      Всего = Всего + 1;
        |    КонецЦикла;
        |  КонецЦикла;
        |  Попытка
        |    Пока Всего > 0 Цикл Всего = Всего - 1; Ждать ПредупреждениеАсинх("Ещё " + Всего); КонецЦикла;
        |    ВызватьИсключение "конец";
        |  Исключение
        |    О = ИнформацияОбОшибке();
        |    Ждать ПредупреждениеАсинх("Поймано");
        |    Сообщить(КраткоеПредставлениеОшибки(ИнформацияОбОшибке()));
        |  КонецПопытки;
        |КонецПроцедуры
        |Процедура Снаружи() Экспорт
        |  Пуск1();
        |  Сообщить("дальше");
        |КонецПроцедуры
    });
    b.call("Снаружи").unwrap();
    assert_eq!(b.said(), "начало|дальше");
    assert_eq!([b.press("Да"), b.press("Нет"), b.press("Да"), b.press("Отмена")], ["А1", "Б1", "А2", "Б2"]);
    assert_eq!([b.press_ok(), b.press_ok(), b.press_ok()], ["Ещё 1", "Ещё 0", "Поймано"]);
    assert_eq!(b.said(), "конец");
    assert!(b.1.asks.borrow().is_empty());
}
impl Base { fn press_ok(&self) -> String { self.answer(|_, _| Value::Undefined) } }

#[test]
fn a_function_waits_for_another() {
    let b = base(bsl_text! {
        |
        |Асинх Функция Спросить(Что, Знач Второе = 1)
        |  Что = Что + "?";
        |  Возврат Ждать ВвестиЧислоАсинх(Второе, Что, 5);
        |КонецФункции
        |Функция Свой(Имя) Сообщить(Имя); Возврат 100; КонецФункции
        |Асинх Процедура Пуск1() Экспорт
        |  Имя = "один";
        |  Р = Свой("сначала") + (Ждать Спросить(Имя)) * 2 + Свой("потом");
        |  Сообщить(Имя + Р);
        |  Если Ложь И Ждать Спросить("лишнее") = 1 Тогда Сообщить("нет");
        |  ИначеЕсли Р = 0 Тогда Сообщить("нет");
        |  ИначеЕсли (Ждать Спросить("два")) = 5 Тогда Сообщить("пять");
        |  Иначе Сообщить("иное"); КонецЕсли;
        |  Т = ?(Р > 0, Ждать Спросить("три"), Ждать Спросить("лишнее"));
        |  О = Спросить("обещание");
        |  Сообщить("" + Т + ТипЗнч(О) + (ТипЗнч(О) = Тип("Обещание")));
        |  Сообщить(Ждать О);
        |  Пока (Ждать Спросить("ещё")) <> 0 Цикл Сообщить("виток"); КонецЦикла;
        |  Сообщить("всё");
        |КонецПроцедуры
    });
    b.call("Пуск1").unwrap();
    let n = |n: i64| b.answer(|_, _| Value::int(n));
    assert_eq!(b.said(), "сначала");
    assert_eq!(n(7), "один?");
    assert_eq!(b.said().replace('\u{a0}', ""), "потом|один214");
    assert_eq!(n(5), "два?");
    assert_eq!(b.said(), "пять");
    assert_eq!(n(3), "три?");
    assert_eq!(b.said(), "3ОбещаниеДа");
    assert_eq!([n(9), n(1), n(0)], ["обещание?", "ещё?", "ещё?"]);
    assert_eq!(b.said(), "9|виток|всё");
}
#[test]
fn errors_go_to_the_one_that_waits() {
    let b = base(bsl_text! {
        |
        |Асинх Функция Плохая(Ждем) Если Ждем Тогда Ждать ПредупреждениеАсинх("миг") КонецЕсли; ВызватьИсключение "беда"; КонецФункции
        |Асинх Процедура Пуск1() Экспорт
        |  Для Каждого Ждем Из СтрРазделить("0,1", ",") Цикл
        |    Попытка Ждать Плохая(Ждем = "1"); Исключение Сообщить("поймана " + КраткоеПредставлениеОшибки(ИнформацияОбОшибке())); КонецПопытки;
        |  КонецЦикла;
        |  Ждать Плохая(Истина);
        |  Сообщить("не здесь");
        |КонецПроцедуры
        |Асинх Процедура Сразу() Экспорт ВызватьИсключение "сразу"; КонецПроцедуры
        |Функция Обычная() Экспорт Возврат Ждать ВопросАсинх("а", РежимДиалогаВопрос.ДаНет); КонецФункции
        |Функция Готовое() Экспорт Возврат Ждать ПодключитьРасширениеРаботыСФайламиАсинх(); КонецФункции
    });
    b.call("Пуск1").unwrap();
    assert_eq!(b.said(), "поймана беда");
    b.press_ok();
    assert_eq!(b.said(), "поймана беда");
    let x = b.press_ok();
    assert!(x.starts_with("! ") && x.contains("беда"), "{x}");
    assert!(b.said().is_empty());
    assert!(b.call("Сразу").unwrap_err().contains("сразу"));
    assert!(b.call("Обычная").unwrap_err().contains("Асинх"));
    assert_eq!(b.1.text(&b.call("Готовое").unwrap()).unwrap(), "Да");
}
#[test]
fn files_answer_later() {
    let b = base(bsl_text! {
        |
        |Процедура Есть(Значение, Имя) Экспорт Сообщить(Имя + Значение); КонецПроцедуры
        |Процедура Всё(Имя) Экспорт Сообщить(Имя); КонецПроцедуры
        |Процедура Беда(Ошибка, СтандартнаяОбработка, Имя) Экспорт СтандартнаяОбработка = Ложь; Сообщить("беда " + Имя); КонецПроцедуры
        |Процедура Положен(Результат, Адрес, Имя, Ещё) Экспорт
        |  Сообщить("" + Результат + (Имя = Ещё) + ?(Адрес = Неопределено, "", ПолучитьСтрокуИзДвоичныхДанных(ПолучитьИзВременногоХранилища(Адрес))));
        |КонецПроцедуры
        |Процедура Много(Файлы, Ещё) Экспорт
        |  Если Файлы = Неопределено Тогда Сообщить("отказ"); Возврат КонецЕсли;
        |  Для Каждого Ф Из Файлы Цикл С = Новый Файл(Ф.Имя); Сообщить(С.Имя + С.Существует() + ЭтоАдресВременногоХранилища(Ф.Хранение)); КонецЦикла;
        |КонецПроцедуры
        |Функция Кому(Имя, Ещё) Возврат Новый ОписаниеОповещения(Имя, Код, Ещё, "Беда", Код); КонецФункции
        |Асинх Процедура Файлы() Экспорт
        |  К = "ПАПКА/";
        |  Т = Новый ТекстовыйДокумент; Т.УстановитьТекст("Салом"); Т.Записать(К + "а.txt", "UTF-8");
        |  Ф = Новый Файл(К + "а.txt");
        |  Ф.НачатьПроверкуСуществования(Кому("Есть", "есть "));
        |  Сообщить("" + Ждать Ф.СуществуетАсинх() + Ждать Ф.ЭтоКаталогАсинх());
        |  Ждать КопироватьФайлАсинх(К + "а.txt", К + "б.txt");
        |  НачатьКопированиеФайла(Кому("Есть", "копия "), К + "а.txt", К + "в.txt");
        |  НачатьУдалениеФайлов(Кому("Всё", "удалено"), К + "б.txt");
        |  НачатьУдалениеФайлов(, К + "в.txt");
        |  НачатьКопированиеФайла(Кому("Есть", "нет"), К + "нету", К + "г.txt");
        |  НачатьПомещениеФайла(Кому("Положен", К + "а.txt"), , К + "а.txt", Ложь);
        |  Попытка Ждать УдалитьФайлыАсинх(); Исключение Сообщить("без имени"); КонецПопытки;
        |  Сообщить((Ждать НайтиФайлыАсинх(К, "*.txt")).Количество());
        |  Д = Ждать СоздатьДвоичныеДанныеИзФайлаАсинх(К + "а.txt");
        |  Сообщить(СтрДлина(ПолучитьСтрокуИзДвоичныхДанных(Д)));
        |КонецПроцедуры
        |Асинх Процедура Выбор() Экспорт
        |  К = "ПАПКА/";
        |  Д = Новый ДиалогВыбораФайла(РежимДиалогаВыбораФайла.Открытие);
        |  Д.Фильтр = "Текст|*.txt"; Д.МножественныйВыбор = Истина; Д.Каталог = К;
        |  В = Ждать Д.ВыбратьАсинх();
        |  Сообщить("" + В.Количество() + (Д.ПолноеИмяФайла = В[0]));
        |  НачатьПомещениеФайлов(Кому("Много", 0), , Д, Истина);
        |  О = Новый ОписаниеПередаваемогоФайла("../вложен/д.txt", ПоместитьВоВременноеХранилище(ПолучитьДвоичныеДанныеИзСтроки("а")));
        |  М = Новый Массив; М.Добавить(О);
        |  НачатьПолучениеФайловССервера(Кому("Много", 0), М, К);
        |  НачатьПолучениеФайлов(Кому("Много", 0), М, , Истина);
        |КонецПроцедуры
    });
    let dir = b.0.join("work");
    std::fs::create_dir_all(&dir).unwrap();
    let m = b.0.join("CommonModules/Код/Ext/Module.bsl");
    std::fs::write(&m, std::fs::read_to_string(&m).unwrap().replace("ПАПКА", &dir.to_string_lossy())).unwrap();
    let b = Base(b.0.clone(), Interp::open(&b.0, ":memory:").unwrap());
    b.call("Файлы").unwrap();
    // handlers wait for the end of the module
    assert_eq!(b.said(), "ДаНет|без имени|1|5");
    b.1.ended_all().unwrap();
    assert_eq!(b.said(), format!("есть Да|копия {}/в.txt|удалено|беда нет|ДаДаСалом", dir.display()));
    b.call("Выбор").unwrap();
    let file = |_: &Interp, _: &[(Value, String)]| registr::later::paths_value([dir.join("а.txt").to_string_lossy().into_owned()].into_iter());
    assert!(b.answer(file).contains("many: true"));
    assert_eq!(b.said(), "1Да");
    b.answer(file);
    b.1.asks.borrow_mut().rotate_left(1);
    assert!(b.answer(|_, _| Value::Undefined).contains("folder: true"));
    b.1.ended_all().unwrap();
    let mut said: Vec<String> = b.said().split('|').map(String::from).collect();
    said.sort();
    assert_eq!(said, ["а.txtДаДа", "д.txtДаДа", "отказ"]);
    assert!(dir.join("вложен/д.txt").exists(), "a name does not lead out of the folder");
}
