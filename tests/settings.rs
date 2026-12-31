//! Storages of settings of the platform: values, descriptions, other users, bases made before the table, and forms that keep their attributes.
use andoza::bsl_text;
use registr::form::form;
use registr::interp::Interp;
use registr::objects::Obj;
use registr::users::Login;
use registr::value::Value;
use std::fs::{create_dir_all, read_to_string, write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The configuration with roles, where a storekeeper may keep settings, and a form that remembers.
struct Base { dir: PathBuf, at: String }
impl Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); } }
fn copy(from: &Path, to: &Path) {
    create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() { let (p, t) = (e.path(), to.join(e.file_name())); if p.is_dir() { copy(&p, &t) } else { std::fs::copy(&p, &t).unwrap(); } }
}
const FORM: &str = r#"<Form xmlns="http://v8.1c.ru/8.3/xcf/logform" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:cfg="http://v8.1c.ru/8.1/data/enterprise/current-config" xmlns:xs="http://www.w3.org/2001/XMLSchema">
<AutoSaveDataInSettings>Use</AutoSaveDataInSettings>
<Events><Event name="OnLoadDataFromSettingsAtServer">ПриЗагрузке</Event><Event name="OnSaveDataInSettingsAtServer">ПриСохранении</Event></Events>
<ChildItems><InputField name="Товар" id="1"><DataPath>Товар</DataPath></InputField></ChildItems>
<Attributes>
<Attribute name="Товар" id="1"><Type><v8:Type>cfg:CatalogRef.Товары</v8:Type></Type><Save><Field>Товар</Field></Save></Attribute>
<Attribute name="Сколько" id="2"><Type><v8:Type>xs:decimal</v8:Type></Type><Save><Field>Сколько</Field></Save></Attribute>
<Attribute name="Прочее" id="3"><Type><v8:Type>xs:decimal</v8:Type></Type></Attribute>
<Attribute name="Сказано" id="4"><Type><v8:Type>xs:string</v8:Type></Type></Attribute>
</Attributes></Form>"#;
const MODULE: &str = bsl_text! {
    |
    |&НаСервере
    |Процедура ПриЗагрузке(Настройки)
    |  Сказано = "пришло " + Настройки.Количество() + Настройки.Получить("Свое");
    |КонецПроцедуры
    |&НаСервере
    |Процедура ПриСохранении(Настройки)
    |  Настройки.Вставить("Свое", " и свое");
    |КонецПроцедуры
    |
};
fn base() -> Base {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let s = format!("settings_{}_{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let dir = std::env::temp_dir().join(format!("registr-{s}"));
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rights"), &dir);
    let f = dir.join("Roles/Кладовщик/Ext/Rights.xml");
    write(&f, read_to_string(&f).unwrap().replace("</Rights>", "<object><name>Configuration.Проба</name><right><name>SaveUserData</name><value>true</value></right></object></Rights>")).unwrap();
    let f = dir.join("CommonForms/Память/Ext");
    create_dir_all(f.join("Form")).unwrap();
    write(f.join("Form.xml"), FORM).unwrap();
    write(f.join("Form/Module.bsl"), MODULE).unwrap();
    #[cfg(feature = "postgres")]
    if let Ok(url) = std::env::var("REGISTR_PG") {
        postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
        return Base { dir, at: format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" }) };
    }
    let at = dir.join("base.db").to_string_lossy().into();
    Base { dir, at }
}
impl Base {
    fn open(&self, name: &str) -> Interp { Interp::open_as(&self.dir, &self.at, Login::Name { name: name.into(), password: if name == "Администратор" { "Пароль1".into() } else { String::new() } }).unwrap() }
}
fn run(i: &Interp, text: &str) -> Result<String, String> { i.call_export("Код.Пуск", vec![Value::str(text)]).map(|v| i.text(&v).unwrap().replace('\u{a0}', "")).map_err(|x| x.to_string()) }
#[track_caller]
fn is(i: &Interp, text: &str, want: &str) { assert_eq!(run(i, text).unwrap(), want) }

#[test]
fn a_setting_comes_back() {
    let b = base();
    let i = b.open("");
    is(&i, "Р = ТипЗнч(ХранилищеОбщихНастроек.Загрузить(\"Окно\", \"Вид\"))", "Неопределено");
    // any value, with a description
    is(&i, "
        О = Новый ОписаниеНастроек; О.Представление = \"Мой вид\"; О.ДополнительныеСвойства.Вставить(\"Цвет\", 7);
        Т = Новый ТаблицаЗначений; Т.Колонки.Добавить(\"А\"); Т.Добавить().А = '20260102'; М = Новый Массив; М.Добавить(Т); М.Добавить(2.5);
        ХранилищеОбщихНастроек.Сохранить(\"Окно\", \"Вид\", Новый Структура(\"М, П\", М, РежимЗаписиДокумента.Проведение), О);
        Д = Новый ОписаниеНастроек;
        З = ХранилищеОбщихНастроек.Загрузить(\"Окно\", \"Вид\", Д);
        Р = Формат(З.М[0][0].А, \"ДФ=dd.MM.yyyy\") + \" \" + З.М[1] + \" \" + (З.П = РежимЗаписиДокумента.Проведение) + \" \" + Д.Представление + Д.ДополнительныеСвойства.Цвет + Д.КлючОбъекта + Д.SettingsKey", "02.01.2026 2,5 Да Мой вид7ОкноВид");
    // storages do not mix, and neither do keys; English names are the same
    is(&i, "
        ХранилищеОбщихНастроек.Сохранить(\"Окно\", , 1); CommonSettingsStorage.Save(\"Окно\", \"вид\", 2); ХранилищеСистемныхНастроек.Сохранить(\"Окно\", \"Вид\", 3); ХранилищеВариантовОтчетов.Сохранить(\"Окно\", \"Вид\", 4);
        ХранилищеНастроекДанныхФорм.Сохранить(\"Окно\", \"Вид\", 5); ХранилищеПользовательскихНастроекОтчетов.Сохранить(\"Окно\", \"Вид\", 6); ХранилищеОбщихНастроек.Сохранить(\"Другое\", \"Вид\", 7);
        Р = \"\" + ХранилищеОбщихНастроек.Загрузить(\"Окно\", \"\") + CommonSettingsStorage.Load(\"Окно\", \"вид\") + ХранилищеСистемныхНастроек.Загрузить(\"Окно\", \"Вид\") + ХранилищеВариантовОтчетов.Загрузить(\"Окно\", \"Вид\") + ХранилищеНастроекДанныхФорм.Загрузить(\"Окно\", \"Вид\") + ХранилищеПользовательскихНастроекОтчетов.Загрузить(\"Окно\", \"Вид\")", "123456");
    // the description alone is changed; the value stays
    is(&i, "О = ХранилищеОбщихНастроек.ПолучитьОписание(\"Окно\", \"вид\"); О.Представление = \"Второй\"; ХранилищеОбщихНастроек.УстановитьОписание(\"Окно\", \"вид\", О); Р = ХранилищеОбщихНастроек.ПолучитьОписание(\"Окно\", \"вид\").Представление + ХранилищеОбщихНастроек.Загрузить(\"Окно\", \"вид\")", "Второй2");
    is(&i, "Р = ТипЗнч(ХранилищеОбщихНастроек.ПолучитьОписание(\"Нет\", \"нет\"))", "Неопределено");
    is(&i, "Л = ХранилищеОбщихНастроек.ПолучитьСписок(\"Окно\"); Р = \"\"; Для Каждого Э Из Л Цикл Р = Р + \"[\" + Э.Значение + \"=\" + Э.Представление + \"]\" КонецЦикла", "[=][Вид=Мой вид][вид=Второй]");
    is(&i, "В = ХранилищеОбщихНастроек.Выбрать(Новый Структура(\"КлючНастроек\", \"Вид\")); Р = \"\"; Пока В.Следующий() Цикл Р = Р + В.КлючОбъекта + ТипЗнч(В.Настройки) + \"(\" + В.Пользователь + \")\" + В.Presentation + \";\" КонецЦикла", "ДругоеЧисло();ОкноСтруктура()Мой вид;");
    is(&i, "ХранилищеОбщихНастроек.Удалить(\"Окно\", \"Вид\"); Р = ХранилищеОбщихНастроек.ПолучитьСписок(\"Окно\").Количество(); ХранилищеОбщихНастроек.Удалить(\"Окно\", Неопределено); Р = \"\" + Р + ХранилищеОбщихНастроек.ПолучитьСписок(\"Окно\").Количество() + ХранилищеОбщихНастроек.Загрузить(\"Другое\", \"Вид\")", "207");
    // what cannot be kept is said
    assert!(run(&i, "ХранилищеОбщихНастроек.Сохранить(\"Окно\", \"Вид\", Новый Запрос)").is_err());
    // another visit, and a base that was made before there was such a table
    drop(i);
    let i = b.open("");
    is(&i, "Р = ХранилищеОбщихНастроек.Загрузить(\"Другое\", \"Вид\")", "7");
    i.db.batch("DROP TABLE \"_Настройки\"").unwrap();
    drop(i);
    is(&b.open(""), "ХранилищеОбщихНастроек.Сохранить(\"А\", \"Б\", 1); Р = ХранилищеОбщихНастроек.Загрузить(\"А\", \"Б\")", "1");
}
#[test]
fn each_user_has_his_own() {
    let b = base();
    { let i = Interp::open(&b.dir, &b.at).unwrap(); i.call_export("Тест.Начать", vec![]).unwrap(); }
    let admin = b.open("Администратор");
    admin.add_user("Склад", "", &["Кладовщик"]).unwrap();
    let store = b.open("Склад");
    let load = "Р = Строка(ХранилищеОбщихНастроек.Загрузить(\"О\", \"К\"))";
    is(&store, "ХранилищеОбщихНастроек.Сохранить(\"О\", \"К\", \"складское\", , \"склад\"); Р = Строка(ХранилищеОбщихНастроек.Загрузить(\"О\", \"К\", , Неопределено))", "складское");
    is(&admin, load, "");
    is(&admin, "ХранилищеОбщихНастроек.Сохранить(\"О\", \"К\", \"главное\"); Р = 1", "1");
    is(&store, load, "складское");
    // only an administrator sees others
    for t in ["Загрузить(\"О\", \"К\", , \"Администратор\")", "Сохранить(\"О\", \"К\", 1, , \"Администратор\")", "Удалить(\"О\", \"К\", \"Администратор\")", "Удалить(\"О\", \"К\", Неопределено)", "ПолучитьСписок(\"О\", \"Администратор\")", "ПолучитьОписание(\"О\", \"К\", \"Администратор\")", "Выбрать(Новый Структура(\"Пользователь\", \"Администратор\"))"] {
        let r = run(&store, &format!("Р = ХранилищеОбщихНастроек.{t}"));
        let r = if t.starts_with("Сохранить") || t.starts_with("Удалить") { run(&store, &format!("ХранилищеОбщихНастроек.{t}")) } else { r };
        assert!(r.as_ref().is_err_and(|x| x.contains("Нарушение прав доступа!")), "{t}: {r:?}");
    }
    let all = "В = ХранилищеОбщихНастроек.Выбрать(); М = Новый Массив; Пока В.Следующий() Цикл М.Добавить(В.Пользователь + \"=\" + В.Настройки) КонецЦикла; С = Новый СписокЗначений; С.ЗагрузитьЗначения(М); С.СортироватьПоЗначению(); Р = СтрСоединить(С.ВыгрузитьЗначения(), \",\")";
    is(&store, all, "Склад=складское");
    is(&admin, all, "Администратор=главное,Склад=складское");
    is(&admin, "Р = ХранилищеОбщихНастроек.Загрузить(\"О\", \"К\", , \"Склад\")", "складское");
    // settings may be kept for a name before there is such a user: he finds them
    run(&admin, "Если ХранилищеОбщихНастроек.Загрузить(\"О\", \"К\", , \"Незнакомец\") <> Неопределено Тогда ВызватьИсключение 1; КонецЕсли; ХранилищеОбщихНастроек.Сохранить(\"О\", \"К\", 5, , \"Незнакомец\"); П = ПользователиИнформационнойБазы.СоздатьПользователя(); П.Имя = \"Незнакомец\"; П.Записать(); Если ХранилищеОбщихНастроек.Загрузить(\"О\", \"К\", , \"Незнакомец\") <> 5 Тогда ВызватьИсключение 2; КонецЕсли; П.Удалить()").unwrap();
    // the right to keep settings; reading needs none
    let manager = b.open("Менеджер");
    assert!(run(&manager, "ХранилищеОбщихНастроек.Сохранить(\"О\", \"К\", 1)").unwrap_err().contains("Нарушение прав доступа!"));
    is(&manager, load, "");
    // a user who is gone leaves nothing
    drop(store);
    let id = admin.users().unwrap().into_iter().find(|u| u.name == "Склад").unwrap().id;
    admin.delete_user(id).unwrap();
    is(&admin, all, "Администратор=главное");
    is(&admin, &format!("ХранилищеОбщихНастроек.Удалить(\"О\", Неопределено, Неопределено); {all}"), "");
}
#[test]
fn a_form_remembers_its_attributes() {
    let b = base();
    let i = b.open("");
    i.call_export("Тест.Начать", vec![]).unwrap();
    let i = b.open("Администратор");
    let open = |i: &Interp| { let f = i.create_form("ОбщаяФорма.Память", &Value::Undefined).unwrap().unwrap(); assert!(i.show_form(&f).unwrap()); f };
    let get = |i: &Interp, f: &Rc<Obj>, n: &str| i.text(&i.get(&Value::Obj(f.clone()), n).unwrap()).unwrap();
    let f = open(&i);
    assert_eq!(get(&i, &f, "сказано"), "");
    let good = i.query("ВЫБРАТЬ Т.Ссылка ИЗ Справочник.Товары КАК Т ГДЕ Т.Наименование = \"Стол\"", &Rc::new(Obj::Struct(Default::default()))).unwrap()[0].rows[0][0].clone();
    for (n, v) in [("товар", good), ("сколько", Value::int(5)), ("прочее", Value::int(6))] { i.set(&Value::Obj(f.clone()), n, v).unwrap() }
    assert!(i.close_form(&f, Value::Undefined, false).unwrap() && !form(&f).open.get());
    assert!(i.messages.borrow().is_empty(), "{:?}", i.messages.borrow());
    drop(i);
    let i = b.open("Администратор");
    let f = open(&i);
    assert_eq!(["товар", "сколько", "прочее", "сказано"].map(|n| get(&i, &f, n)), ["Стол", "5", "0", "пришло 3 и свое"]);
}
