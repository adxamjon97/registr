//! `ДополнительныеНастройкиАутентификации`: settings of the recovery of a password and the list of leaked passwords.
use andoza::bsl_text;
use registr::interp::Interp;
use registr::value::Value;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

struct Dir(PathBuf);
impl Drop for Dir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
impl Dir {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let d = std::env::temp_dir().join(format!("registr-auth-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(d.join("CommonModules/Проба/Ext")).unwrap();
        std::fs::write(d.join("CommonModules/Проба.xml"), "<MetaDataObject xmlns=\"http://v8.1c.ru/8.3/MDClasses\"><CommonModule><Properties><Name>Проба</Name><Server>true</Server></Properties></CommonModule></MetaDataObject>").unwrap();
        std::fs::write(d.join("CommonModules/Проба/Ext/Module.bsl"), bsl_text! {
            |Функция Пуск(Текст) Экспорт
            |Перем Р;
            |Выполнить(Текст);
            |Возврат Р;
            |КонецФункции
            |
        }).unwrap();
        Self(d)
    }
    fn open(&self) -> Interp { Interp::open(&self.0, &self.0.join("base.db").to_string_lossy()).unwrap() }
}
fn run(i: &Interp, text: &str) -> String { i.call_export("Проба.Пуск", vec![Value::str(text)]).and_then(|v| i.text(&v)).unwrap_or_else(|x| format!("ошибка: {x}")) }

#[test]
fn settings_of_the_recovery_stay_in_the_base() {
    let d = Dir::new();
    let read = "Н = ДополнительныеНастройкиАутентификации.ПолучитьНастройкиВосстановленияПароля(); Р = Строка(Н.СпособВосстановленияПароля) + \"|\" + Н.АдресСервераSMTP + \"|\" + Н.ПортSMTP + \"|\" + Н.ИспользоватьSSL + \"|\" + Н.ДлинаКодаПодтверждения + \"|\" + Н.ПарольSMTP;";
    {
        let i = d.open();
        assert_eq!(run(&i, read), "Нет||0|Нет|6|");
        let set = "Н = ДополнительныеНастройкиАутентификации.ПолучитьНастройкиВосстановленияПароля(); Н.СпособВосстановленияПароля = СпособВосстановленияПароляПользователяИнформационнойБазы.ОтправкаКодаПодтвержденияПоЗаданнымПараметрам; ЗаполнитьЗначенияСвойств(Н, Новый Структура(\"АдресСервераSMTP, ПортSMTP, ИспользоватьSSL, ПарольSMTP\", \"mail.example.ru\", 465, Истина, \"Yashirin-Kalit-77\")); ДополнительныеНастройкиАутентификации.УстановитьНастройкиВосстановленияПароля(Н); Р = 1;";
        assert_eq!(run(&i, set), "1");
        assert!(run(&i, "ДополнительныеНастройкиАутентификации.УстановитьНастройкиВосстановленияПароля(5)").contains("НастройкиВосстановленияПароля"));
    }
    assert_eq!(run(&d.open(), read), "ОтправкаКодаПодтвержденияПоЗаданнымПараметрам|mail.example.ru|465|Да|6|");
    // the password of the mail server is in no file, the journal among them
    let files = || std::fs::read_dir(&d.0).unwrap().flatten().filter(|f| f.path().is_file());
    let holds = |t: &str, wide: bool| files().any(|f| { let b = std::fs::read(f.path()).unwrap(); let w: Vec<u8> = if wide { t.encode_utf16().flat_map(u16::to_le_bytes).collect() } else { t.bytes().collect() }; b.windows(w.len()).any(|x| x == w) });
    assert!(!holds("Yashirin-Kalit-77", false) && !holds("Yashirin-Kalit-77", true));
}
#[test]
fn a_leaked_password_is_not_taken() {
    let d = Dir::new();
    let i = d.open();
    let list = "С = ДополнительныеНастройкиАутентификации.СписокПроверкиРаскрытияПароля;";
    let user = |p: &str| run(&i, &format!("П = ПользователиИнформационнойБазы.СоздатьПользователя(); П.Имя = \"Анна\"; П.Пароль = \"{p}\"; Р = \"принят\";"));

    assert_eq!(run(&i, &format!("{list} М = Новый Массив; М.Добавить(\"Qwerty-123\"); М.Добавить(\"Qwerty-123\"); М.Добавить(\"Parol-2026\"); С.УстановитьСписокИзПаролей(М); Р = С.ПолучитьКоличествоСохраняемыхЗначенийПаролей();")), "2");
    // the check is off
    assert_eq!(user("Qwerty-123"), "принят");
    assert_eq!(run(&i, "УстановитьПроверкуРаскрытияПаролейПользователей(Истина); Р = ПолучитьПроверкуРаскрытияПаролейПользователей();"), "Да");
    assert!(user("Qwerty-123").contains("в списке раскрытых"));
    assert!(i.add_user("Борис", "Parol-2026", &[]).is_err_and(|x| x.to_string().contains("в списке раскрытых")));
    assert_eq!(user("Qwerty-124"), "принят");
    assert_eq!(run(&i, "Р = Строка(ПолитикиПаролейПользователей.ПроверитьСоответствиеПароляПолитике(\"Qwerty-123\")[0]);"), "НеСоответствуетТребованиямПроверкиРаскрытия");
    // the list is put aside, the check stays
    let own = |y: &str| run(&i, &format!("Н = ДополнительныеНастройкиАутентификации.ПолучитьНастройкиПроверкиРаскрытияПароля(); Н.ИспользоватьЗаданныйСписокПроверкиРаскрытияПароля = {y}; ДополнительныеНастройкиАутентификации.УстановитьНастройкиПроверкиРаскрытияПароля(Н); Р = 1;"));
    assert_eq!(own("Ложь"), "1");
    assert_eq!(user("Qwerty-123"), "принят");
    assert_eq!(own("Истина"), "1");
    assert!(user("Qwerty-123").contains("в списке раскрытых"));
}
#[test]
fn a_list_of_hashes() {
    let d = Dir::new();
    let i = d.open();
    // SHA-1 of «abc» in Base64 and of «password» as public lists have it
    let set = |v: &str| run(&i, &format!("С = ДополнительныеНастройкиАутентификации.СписокПроверкиРаскрытияПароля; С.УстановитьСписокИзСохраняемыхЗначенийПаролей(СтрРазделить(\"{v}\", \",\")); УстановитьПроверкуРаскрытияПаролейПользователей(Истина); Р = СтрСоединить(С.ПолучитьСписокСохраняемыхЗначенийПаролей(), \",\");"));
    assert_eq!(set("qZk+NkcGgWq6PiVxeFDCbJzQ2J0=,5BAA61E4C9B93F3F0682250B6CF8331B7EE68FD8"), "W6ph5Mm5Pz8GgiULbPgzG37mj9g=,qZk+NkcGgWq6PiVxeFDCbJzQ2J0=");
    for p in ["abc", "password"] { assert!(i.add_user("Анна", p, &[]).is_err_and(|x| x.to_string().contains("в списке раскрытых")), "{p}") }
    assert!(set("не хеш").contains("SHA-1"));
    assert_eq!(set(""), "");
}
#[test]
fn what_is_not_here_is_not_turned_on_in_silence() {
    let d = Dir::new();
    let i = d.open();
    let set = |kind: &str, name: &str| run(&i, &format!("Н = ДополнительныеНастройкиАутентификации.Получить{kind}(); Н.{name} = Истина; ДополнительныеНастройкиАутентификации.Установить{kind}(Н);"));
    assert!(set("НастройкиПроверкиРаскрытияПароля", "ИспользоватьСервисПроверкиРаскрытияПароля").contains("не поддерживается"));
    assert!(set("НастройкиПроверкиРаскрытияПароля", "ИспользоватьСтандартныйСписокПроверкиРаскрытияПароля").contains("задайте свой список"));
    assert!(set("НастройкиАвтоматическогоСохраненияАутентификации", "РазрешитьСохранение").contains("не поддерживается"));
}
