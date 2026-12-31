//! Extensions: one the configuration does not load with is not let in, and code of one in the safe mode opens nothing outside of the base.
use andoza::bsl_text;
use registr::ext::Parcel;
use registr::form::Ask;
use registr::interp::Interp;
use registr::users::Login;
use registr::value::Value;
use std::fs::{create_dir_all, write};
use std::path::{Path, PathBuf};
use std::process::Command;

const NS: &str = r#"xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xs="http://www.w3.org/2001/XMLSchema" version="2.18""#;
const MODULE: &str = bsl_text! {
    |
    |Функция Режим(Ждем = -1) Экспорт
    |  Возврат "база" + БезопасныйРежим();
    |КонецФункции
    |Функция Читать(Имя) Экспорт
    |  Т = Новый ТекстовыйДокумент;
    |  Т.Прочитать(Имя);
    |  Возврат "прочел";
    |КонецФункции
    |Процедура Шаг(Список) Экспорт
    |  Список.Добавить("база" + БезопасныйРежим());
    |КонецПроцедуры
    |Функция Расчет() Экспорт
    |  Список = Новый Массив;
    |  Попытка Шаг(Список) Исключение Список.Добавить("ошибка" + БезопасныйРежим()) КонецПопытки;
    |  Список.Добавить("потом" + БезопасныйРежим());
    |  Возврат СтрСоединить(Список, ",");
    |КонецФункции
    |Функция Сам() Экспорт
    |  УстановитьОтключениеБезопасногоРежима(Истина);
    |  Возврат "" + БезопасныйРежим() + Режим();
    |КонецФункции
    |Асинх Процедура Потом() Экспорт
    |  Ждать ПредупреждениеАсинх("миг");
    |  Сообщить("" + БезопасныйРежим());
    |  УстановитьБезопасныйРежим(Ложь);
    |  Сообщить("" + БезопасныйРежим());
    |КонецПроцедуры
    |
};
/// A base with the configuration of the tests and a common module more.
struct Base { dir: PathBuf, at: String }
impl Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); } }

fn copy(from: &Path, to: &Path) {
    create_dir_all(to).unwrap();
    std::fs::read_dir(from).unwrap().flatten().for_each(|e| {
        let (p, t) = (e.path(), to.join(e.file_name()));
        if p.is_dir() { copy(&p, &t) } else { std::fs::copy(&p, &t).map(|_| ()).unwrap() }
    });
}
fn put(p: PathBuf, text: &str) { create_dir_all(p.parent().unwrap()).unwrap(); write(p, text).unwrap() }
fn module(name: &str, adopted: bool, more: &str) -> String {
    let own = if adopted { "<ObjectBelonging>Adopted</ObjectBelonging>" } else { "" };
    format!("<MetaDataObject {NS}><CommonModule uuid=\"5b0c51de-7a14-4f0e-9a55-{:012x}\"><Properties>{own}<Name>{name}</Name><Global>false</Global><Server>true</Server>{more}</Properties></CommonModule></MetaDataObject>", name.bytes().fold(7u64, |h, b| (h * 31 + b as u64) & 0xffff_ffff))
}
fn base() -> Base {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let tmp = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/tmp");
    std::env::set_var("REGISTR_CACHE", tmp.join(format!("ext_safe_cache_{}", std::process::id())));
    // not the temporary folder of the system: that one is open to the safe mode
    let dir = tmp.join(format!("ext_safe_{}_{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cfg"), &dir.join("cfg"));
    put(dir.join("cfg/CommonModules/Общий.xml"), &module("Общий", false, ""));
    put(dir.join("cfg/CommonModules/Общий/Ext/Module.bsl"), MODULE);
    put(dir.join("cfg/Catalogs/Склады/Ext/ObjectModule.bsl"), bsl_text! {
        |Перем Сказано Экспорт;
        |Процедура ПередЗаписью(Отказ)
        |КонецПроцедуры
        |Сказано = "база" + БезопасныйРежим();
        |
    });
    put(dir.join("cfg/Configuration.xml"), &format!("<MetaDataObject {NS}><Configuration uuid=\"5b0c51de-7a14-4f0e-9a55-1f6f2b9d7c32\"><Properties><Name>Проба</Name></Properties><ChildObjects>\n\t\t\t<CommonModule>Общий</CommonModule>\n\t\t</ChildObjects></Configuration></MetaDataObject>"));
    let at = dir.join("base.db").to_string_lossy().into_owned();
    Base { dir, at }
}
impl Base {
    fn cfg(&self) -> PathBuf { self.dir.join("cfg") }
    fn open(&self) -> Interp { Interp::open(&self.cfg(), &self.at).unwrap() }
    fn aside(&self) -> Interp { Interp::open_for_extensions(&self.cfg(), &self.at, Login::Env).unwrap() }
    fn ext(&self, words: &[&str]) -> Result<String, String> { self.aside().extensions_by_words(words) }
    /// A folder with an extension that has a module for `Общий`.
    fn extension(&self, name: &str, code: &str) -> PathBuf {
        let d = self.dir.join(name);
        put(d.join("Configuration.xml"), &format!("<MetaDataObject {NS}><Configuration uuid=\"5b0c51de-7a14-4f0e-9a55-1f6f2b9d7c33\"><Properties><ObjectBelonging>Adopted</ObjectBelonging><Name>{name}</Name><ConfigurationExtensionPurpose>Customization</ConfigurationExtensionPurpose><Version>1.0</Version></Properties><ChildObjects><CommonModule>Общий</CommonModule></ChildObjects></Configuration></MetaDataObject>"));
        put(d.join("CommonModules/Общий.xml"), &module("Общий", true, ""));
        put(d.join("CommonModules/Общий/Ext/Module.bsl"), code);
        d
    }
    /// One with a report that has no number: the configuration does not load with it.
    fn broken(&self, name: &str) -> PathBuf {
        let d = self.extension(name, "");
        put(d.join("Reports/Свой.xml"), &format!("<MetaDataObject {NS}><Report><Properties><Name>Свой</Name></Properties></Report></MetaDataObject>"));
        d
    }
    /// The base with this extension in it.
    fn with(&self, code: &str) -> Interp {
        self.ext(&["add", &self.extension("Е", code).to_string_lossy()]).unwrap();
        self.open()
    }
}
fn run(i: &Interp, text: &str) -> Result<String, String> { i.call_export("Код.Пуск", vec![Value::str(text)]).map(|v| i.text(&v).unwrap()).map_err(|x| x.to_string()) }
#[track_caller]
fn is(i: &Interp, text: &str, want: &str) { assert_eq!(run(i, text).unwrap(), want, "{text}") }

// ---- adding
const WHY: &str = if cfg!(windows) {
    r"Расширение «Плохое» не подключено, с ним конфигурация не загружается: Reports\Свой.xml: нет Report с uuid и именем"
} else {
    "Расширение «Плохое» не подключено, с ним конфигурация не загружается: Reports/Свой.xml: нет Report с uuid и именем"
};

#[test]
fn one_the_configuration_does_not_load_with_is_refused() {
    let b = base();
    drop(b.open());
    let bad = b.broken("Плохое").to_string_lossy().into_owned();
    assert_eq!(b.ext(&["add", &bad]), Err(WHY.into()));
    assert_eq!(b.ext(&["add", &bad, "--link"]), Err(WHY.into()));
    assert_eq!(b.ext(&[]).unwrap(), "Расширений нет");
    is(&b.open(), "Р = Общий.Режим()", "базаНет");
}
#[test]
fn new_files_do_not_replace_good_ones_when_they_are_bad() {
    let b = base();
    let i = b.with(bsl_text! {
        |&Вместо("Режим")
        |Функция Е_Режим(Ждем)
        |  Возврат "первая";
        |КонецФункции
        |
    });
    is(&i, "Р = Общий.Режим()", "первая");
    drop(i);
    assert!(b.ext(&["add", &b.broken("Е").to_string_lossy()]).is_err());
    is(&b.open(), "Р = Общий.Режим()", "первая");
}
#[test]
fn turning_on_is_proved_and_turning_off_is_not() {
    let b = base();
    b.with("");
    b.ext(&["off", "Е"]).unwrap();
    // what is turned off hurts nobody: new files are kept without a look
    let bad = b.broken("Е");
    b.ext(&["add", &bad.to_string_lossy()]).unwrap();
    assert!(b.ext(&["on", "Е"]).unwrap_err().contains("нет Report с uuid и именем"));
    let i = b.aside();
    let id = i.extensions().unwrap()[0].id.clone();
    assert!(i.switch_extension(&id, true, true).unwrap_err().contains("не загружается"));
    i.switch_extension(&id, false, false).unwrap();
    assert!(!i.extensions().unwrap()[0].active);
    drop(i);
    b.open();
    b.ext(&["remove", "Е"]).unwrap();
}
#[test]
fn a_base_that_does_not_open_is_mended() {
    let b = base();
    let d = b.extension("Е", "");
    b.ext(&["add", &d.to_string_lossy(), "--link"]).unwrap();
    b.broken("Е");
    assert!(Interp::open(&b.cfg(), &b.at).is_err());
    // its safe mode may be switched while it is on: nothing new comes to work
    let i = b.aside();
    i.switch_extension(&i.extensions().unwrap()[0].id, true, false).unwrap();
    drop(i);
    assert!(b.ext(&["add", &b.extension("Хорошее", "").to_string_lossy()]).unwrap_err().contains("нет Report"));
    b.ext(&["off", "Е"]).unwrap();
    b.open();
}
#[test]
fn a_module_gets_the_reason() {
    let b = base();
    let i = b.open();
    let files = |d: &Path| { let f = b.dir.join("x.zip"); let _ = std::fs::remove_file(&f); registr_pack(d, &f); f.to_string_lossy().into_owned() };
    let add = |f: &str| format!("Х = РасширенияКонфигурации.Создать(); Попытка Х.Записать(Новый ДвоичныеДанные(\"{f}\")); Р = \"да\"; Исключение Р = ИнформацияОбОшибке().Описание; КонецПопытки; Р = Р + РасширенияКонфигурации.Получить().Количество()");
    let said = run(&i, &add(&files(&b.broken("Плохое")))).unwrap();
    assert!(said.contains(&format!("{WHY} (Записать)0")), "{said}");
    assert_eq!(run(&i, &add(&files(&b.extension("Е", "")))).unwrap(), "да1");
    // turned on by a module
    is(&i, "Х = РасширенияКонфигурации.Получить()[0]; Х.Активно = Ложь; Х.Записать(); Р = 1", "1");
    is(&i, &format!("Х = РасширенияКонфигурации.Получить()[0]; Х.Записать(Новый ДвоичныеДанные(\"{}\")); Х.Активно = Истина; Попытка Х.Записать(); Р = \"да\"; Исключение Р = СтрНайти(ИнформацияОбОшибке().Описание, \"не загружается\") > 0; КонецПопытки; Р = \"\" + Р + РасширенияКонфигурации.Получить()[0].Активно", files(&b.broken("Е"))), "ДаНет");
    assert!(Interp::open(&b.cfg(), &b.at).is_ok());
}
/// A ZIP of a folder, made by the base itself.
fn registr_pack(d: &Path, to: &Path) {
    let i = Interp::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cfg"), &to.with_extension("db").to_string_lossy()).unwrap();
    run(&i, &format!("З = Новый ЗаписьZipФайла(\"{}\"); З.Добавить(\"{}/*\", РежимСохраненияПутейZIP.СохранятьОтносительныеПути, РежимОбработкиПодкаталоговZIP.ОбрабатыватьРекурсивно); З.Записать()", to.display(), d.display())).unwrap();
}
#[test]
fn what_was_proved_in_another_thread_is_not_proved_again() {
    let b = base();
    let i = b.open();
    let p = Parcel::read(&b.extension("Е", "")).unwrap();
    let t = i.add_trial(&p, "").unwrap().unwrap();
    let proof = std::thread::spawn(move || t.run()).join().unwrap().unwrap();
    assert!(i.add_trial(&p, "").unwrap().unwrap().is(&proof));
    // a proof of another set counts for nothing
    let bad = Parcel::read(&b.broken("Плохое")).unwrap();
    assert_eq!(i.add_proved(&bad, "", Some(&proof)).unwrap_err(), WHY);
    assert_eq!(i.add_proved(&p, "", Some(&proof)), Ok(None));
    assert!(i.on_trial(&i.extensions().unwrap()[0].id).unwrap().is_none());
}
#[test]
fn a_name_that_is_not_a_name_is_refused() {
    let b = base();
    let d = b.extension("Е", "");
    let f = d.join("Configuration.xml");
    write(&f, std::fs::read_to_string(&f).unwrap().replace("<Name>Е</Name>", "<Name>Е\nКод</Name>")).unwrap();
    assert!(b.ext(&["add", &d.to_string_lossy()]).unwrap_err().contains("неверное имя"));
}
#[test]
fn the_command_line_refuses_and_the_base_opens() {
    let b = base();
    let go = |a: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_registr")).args(a).output().unwrap();
        (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr))
    };
    let cfg = b.cfg().to_string_lossy().into_owned();
    drop(b.open());
    let (ok, said) = go(&["ext", &cfg, &b.at, "add", &b.broken("Плохое").to_string_lossy()]);
    assert!(!ok && said.contains(WHY), "{said}");
    let (ok, said) = go(&["ext", &cfg, &b.at, "list"]);
    assert!(ok && said.contains("Расширений нет"), "{said}");
    let (ok, said) = go(&["ext", &cfg, &b.at, "add", &b.extension("Е", "").to_string_lossy()]);
    assert!(ok && said.contains("включено"), "{said}");
    b.open();
}

// ---- the safe mode
const HOOKS: &str = bsl_text! {
    |
    |&Вместо("Режим")
    |Функция Е_Режим(Ждем)
    |  Возврат "свой" + БезопасныйРежим() + ПродолжитьВызов(Ждем) + БезопасныйРежим();
    |КонецФункции
    |&Вместо("Читать")
    |Функция Е_Читать(Имя)
    |  Попытка Возврат ПродолжитьВызов(Имя) Исключение Возврат ИнформацияОбОшибке().Описание КонецПопытки;
    |КонецФункции
    |Функция Е_Выйти(Как) Экспорт
    |  Попытка Выполнить(Как) Исключение КонецПопытки;
    |  Возврат "" + БезопасныйРежим() + ПривилегированныйРежим();
    |КонецФункции
    |
};
#[test]
fn hooks_and_what_they_call_are_in_the_safe_mode() {
    let b = base();
    let i = b.with(HOOKS);
    is(&i, "Р = Общий.Режим() + БезопасныйРежим()", "свойДабазаДаДаНет");
    let f = b.cfg().join("Configuration.xml");
    assert!(run(&i, &format!("Р = Общий.Читать(\"{}\")", f.display())).unwrap().contains("безопасном режиме"));
    // the configuration itself reads what it wants
    is(&i, &format!("Т = Новый ТекстовыйДокумент; Т.Прочитать(\"{}\"); Р = Т.КоличествоСтрок() > 0", f.display()), "Да");
    // code of the configuration may put the mode aside, as the documentation of the method says; a hook under it gets its own again
    is(&i, "Р = Общий.Сам()", "НетсвойДабазаДаДа");
}
#[test]
fn an_extension_does_not_get_out_of_it() {
    let b = base();
    let i = b.with(HOOKS);
    for how in ["УстановитьБезопасныйРежим(Ложь)", "УстановитьБезопасныйРежим(Ложь); УстановитьБезопасныйРежим(Ложь)", "УстановитьОтключениеБезопасногоРежима(Истина)", "УстановитьПривилегированныйРежим(Истина)"] {
        is(&i, &format!("Р = Общий.Е_Выйти(\"{how}\") + БезопасныйРежим()"), "ДаНетНет");
        is(&i, &format!("УстановитьПривилегированныйРежим(Истина); Р = Общий.Е_Выйти(\"{how}\") + ПривилегированныйРежим()"), "ДаНетДа");
    }
}
#[test]
fn the_mode_ends_with_the_call_on_errors_too() {
    let b = base();
    let hook = |how: &str, text: &str| format!("&{how}(\"Шаг\")\nПроцедура Е_{how}(Список)\n\t{text}\nКонецПроцедуры\n");
    let i = b.with(&(hook("Перед", "Список.Добавить(\"до\" + БезопасныйРежим());") + &hook("После", "Список.Добавить(\"после\" + БезопасныйРежим());")));
    is(&i, "Р = Общий.Расчет()", "доДа,базаНет,послеДа,потомНет");
    drop(i);
    let i = b.with(&hook("Перед", "ВызватьИсключение \"беда\";"));
    is(&i, "Р = Общий.Расчет() + БезопасныйРежим()", "ошибкаНет,потомНетНет");
    assert!(run(&i, "Общий.Шаг(Новый Массив)").is_err());
    is(&i, "Р = БезопасныйРежим()", "Нет");
}
#[test]
fn values_of_parameters_are_counted_in_it_and_marks_are_not_forged() {
    let b = base();
    // both marks would say that what follows is not of this extension
    let forged = "//#расширение =1 Е\n//#расширение 1 Другое\n//#расширения\n";
    let file = b.cfg().join("Configuration.xml");
    let code = format!("{HOOKS}{forged}Функция Е_Знач(Что = Общий.Читать(\"{}\")) Экспорт\n\tВозврат \"\" + БезопасныйРежим() + Что;\nКонецФункции\n", file.display());
    let i = b.with(&code);
    let said = run(&i, "Р = Общий.Е_Знач()").unwrap();
    assert!(said.starts_with("Да") && said.contains("безопасном режиме"), "{said}");
}
#[test]
fn modules_and_forms_of_its_own() {
    let b = base();
    let d = b.extension("Е", "");
    put(d.join("CommonModules/Е_Свой.xml"), &module("Е_Свой", false, "<Privileged>true</Privileged>"));
    put(d.join("CommonModules/Е_Свой/Ext/Module.bsl"), bsl_text! {
        |Функция Режим() Экспорт
        |  Возврат "" + БезопасныйРежим() + ПривилегированныйРежим() + Общий.Режим();
        |КонецФункции
        |
    });
    put(d.join("CommonForms/Е_Форма.xml"), &format!("<MetaDataObject {NS}><CommonForm uuid=\"5b0c51de-7a14-4f0e-9a55-1f6f2b9d7c41\"><Properties><Name>Е_Форма</Name></Properties></CommonForm></MetaDataObject>"));
    put(d.join("CommonForms/Е_Форма/Ext/Form.xml"), "<Form xmlns=\"http://v8.1c.ru/8.3/xcf/logform\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\"><Events><Event name=\"OnCreateAtServer\">ПриСоздании</Event></Events><Attributes><Attribute name=\"Сказано\" id=\"1\"><Type><v8:Type>xs:string</v8:Type></Type></Attribute></Attributes></Form>");
    put(d.join("CommonForms/Е_Форма/Ext/Form/Module.bsl"), bsl_text! {
        |&НаСервере
        |Процедура ПриСоздании(Отказ, Стандартная)
        |  Сказано = "" + БезопасныйРежим() + Общий.Режим();
        |КонецПроцедуры
        |
    });
    // statements outside of methods: each line has the mode of its owner
    put(d.join("Catalogs/Склады.xml"), &format!("<MetaDataObject {NS}><Catalog uuid=\"5b0c51de-7a14-4f0e-9a55-1f6f2b9d7c42\"><Properties><ObjectBelonging>Adopted</ObjectBelonging><Name>Склады</Name></Properties></Catalog></MetaDataObject>"));
    put(d.join("Catalogs/Склады/Ext/ObjectModule.bsl"), bsl_text! {
        |&После("ПередЗаписью")
        |Процедура Е_ПередЗаписью(Отказ)
        |  Сказано = "перед" + БезопасныйРежим();
        |КонецПроцедуры
        |Сказано = Сказано + "свое" + БезопасныйРежим();
        |
    });
    b.ext(&["add", &d.to_string_lossy()]).unwrap();
    let i = b.open();
    is(&i, "Р = Е_Свой.Режим() + БезопасныйРежим()", "ДаНетбазаДаНет");
    is(&i, "Э = Справочники.Склады.СоздатьЭлемент(); Р = Э.Сказано; Э.Наименование = \"А\"; Э.Записать(); Р = Р + Э.Сказано + БезопасныйРежим()", "базаНетсвоеДапередДаНет");
    is(&i, "Р = ПолучитьФорму(\"ОбщаяФорма.Е_Форма\").Сказано + БезопасныйРежим()", "ДабазаДаНет");
}
#[test]
fn without_the_mark_it_works_as_the_configuration_does() {
    let b = base();
    drop(b.with(HOOKS));
    let i = b.aside();
    i.switch_extension(&i.extensions().unwrap()[0].id, true, false).unwrap();
    drop(i);
    let i = b.open();
    is(&i, "Р = Общий.Режим()", "свойНетбазаНетНет");
    is(&i, &format!("Р = Общий.Читать(\"{}\")", b.cfg().join("Configuration.xml").display()), "прочел");
    drop(i);
    // two of them in one module: each has its own mark
    b.ext(&["add", &b.extension("Д", bsl_text! {
        |&Вместо("Режим")
        |Функция Д_Режим(Ждем)
        |  Возврат "второй" + БезопасныйРежим() + ПродолжитьВызов(Ждем);
        |КонецФункции
        |
    }).to_string_lossy()]).unwrap();
    is(&b.open(), "Р = Общий.Режим()", "второйДасвойДабазаДаДа");
    b.ext(&["up", "Д"]).unwrap();
    is(&b.open(), "Р = Общий.Режим()", "свойНетвторойДабазаДаНет");
}
#[test]
fn a_method_that_waits_goes_on_in_it() {
    let b = base();
    let i = b.with(bsl_text! {
        |Процедура Е_Начать() Экспорт
        |  Потом();
        |КонецПроцедуры
        |
    });
    let warned = |i: &Interp| {
        let Some(Ask::Warning { notify, .. }) = i.asks.borrow_mut().pop() else { panic!("no question") };
        i.notify(&notify, Value::Undefined).unwrap();
        i.messages.borrow_mut().drain(..).collect::<Vec<_>>()
    };
    i.call_export("Общий.Е_Начать", vec![]).unwrap();
    assert_eq!(warned(&i), ["Да", "Да"]);
    i.call_export("Общий.Потом", vec![]).unwrap();
    assert_eq!(warned(&i), ["Нет", "Нет"]);
    is(&i, "Р = БезопасныйРежим()", "Нет");
}
#[test]
fn it_does_not_change_its_own_mark() {
    let b = base();
    let i = b.with(bsl_text! {
        |Функция Е_Снять() Экспорт
        |  Х = РасширенияКонфигурации.Получить()[0];
        |  Х.БезопасныйРежим = Ложь;
        |  Х.Записать();
        |  Возврат 1;
        |КонецФункции
        |
    });
    assert!(run(&i, "Р = Общий.Е_Снять()").unwrap_err().contains("безопасном режиме"));
    assert!(i.extensions().unwrap()[0].safe);
}
