//! Several programs post at one base in a file, and some are cut off in the middle: what was told to be posted is there.
use andoza::text;
use registr::db::{Db, Sql};
use registr::interp::Interp;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const MODULE: &str = text!(
    r#"
    |Процедура Завести() Экспорт
    |  Константы.РазрешитьМинус.Установить(Истина);
    |  Склад = Справочники.Склады.СоздатьЭлемент(); Склад.Наименование = "Склад"; Склад.Записать();
    |  Контрагент = Справочники.Контрагенты.СоздатьЭлемент(); Контрагент.Наименование = "Клиент"; Контрагент.Записать();
    |  Товар = Справочники.Товары.СоздатьЭлемент(); Товар.Наименование = "Чай"; Товар.Записать();
    |КонецПроцедуры
    |Процедура Продать(Раз)
    |  Склад = Справочники.Склады.НайтиПоНаименованию("Склад");
    |  Контрагент = Справочники.Контрагенты.НайтиПоНаименованию("Клиент");
    |  Товар = Справочники.Товары.НайтиПоНаименованию("Чай");
    |  Для Номер = 1 По Раз Цикл
    |    Документ = Документы.Реализация.СоздатьДокумент();
    |    Документ.Дата = '20261231100000'; Документ.Контрагент = Контрагент; Документ.Склад = Склад;
    |    Строка = Документ.Товары.Добавить(); Строка.Товар = Товар; Строка.Количество = 1; Строка.Цена = 10; Строка.Сумма = 10;
    |    Документ.Записать(РежимЗаписиДокумента.Проведение);
    |    Запись = Новый ЗаписьТекста("told.txt", КодировкаТекста.UTF8, , Истина);
    |    Запись.ЗаписатьСтроку("told " + Документ.Ссылка.УникальныйИдентификатор());
    |    Запись.Закрыть();
    |  КонецЦикла;
    |КонецПроцедуры
    |Процедура Немного() Экспорт
    |  Продать(15);
    |КонецПроцедуры
    |Процедура БезКонца() Экспорт
    |  Продать(1000000);
    |КонецПроцедуры
    |Функция Есть() Экспорт
    |  Ключи = Новый Массив;
    |  Выборка = Документы.Реализация.Выбрать();
    |  Пока Выборка.Следующий() Цикл
    |    Если Выборка.Проведен Тогда Ключи.Добавить("" + Выборка.Ссылка.УникальныйИдентификатор()); КонецЕсли;
    |  КонецЦикла;
    |  Возврат СтрСоединить(Ключи, " ");
    |КонецФункции
    |Функция Остаток() Экспорт
    |  Запрос = Новый Запрос("ВЫБРАТЬ СУММА(О.КоличествоОстаток) КАК К ИЗ РегистрНакопления.ОстаткиТоваров.Остатки КАК О");
    |  Выборка = Запрос.Выполнить().Выбрать(); Выборка.Следующий();
    |  Возврат Выборка.К;
    |КонецФункции"#
);

struct Shop(PathBuf);
impl Shop {
    fn new(name: &str) -> Shop {
        let folder = std::env::temp_dir().join(format!("registr-together-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        copy(&root.join("examples/savdo"), &folder.join("cfg"));
        copy(&root.join("bench/cfg/CommonModules"), &folder.join("cfg/CommonModules"));
        std::fs::write(folder.join("cfg/CommonModules/Стенд/Ext/Module.bsl"), MODULE).unwrap();
        let configuration = folder.join("cfg/Configuration.xml");
        let text = std::fs::read_to_string(&configuration).unwrap();
        let module = "<CommonModule>Торговля</CommonModule>";
        std::fs::write(configuration, text.replace(module, &format!("{module}<CommonModule>Стенд</CommonModule>"))).unwrap();
        let shop = Shop(folder);
        shop.open().call_export("Стенд.Завести", vec![]).unwrap();
        shop
    }
    fn base(&self) -> PathBuf { self.0.join("base.db") }
    fn open(&self) -> Interp { Interp::open(&self.0.join("cfg"), &self.base().to_string_lossy()).unwrap() }
    fn start(&self, method: &str) -> Child {
        Command::new(env!("CARGO_BIN_EXE_registr")).current_dir(&self.0).args(["call", "cfg", "base.db", method]).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().unwrap()
    }
    /// Documents that a program was told are posted; a line cut by the end of the program is no promise.
    fn told(&self) -> HashSet<String> {
        let text = std::fs::read(self.0.join("told.txt")).unwrap_or_default();
        String::from_utf8_lossy(&text).lines().filter_map(|line| line.split_once("told ")).map(|(_, key)| key.trim().to_string()).filter(|key| key.len() == 36).collect()
    }
    /// What is told is there, and the totals agree with it.
    fn check(&self) -> usize {
        let host = self.open();
        let there: HashSet<String> = host.call_export("Стенд.Есть", vec![]).unwrap().text().split(' ').map(str::to_string).collect();
        assert_eq!(self.told().difference(&there).count(), 0, "a posted document is lost");
        let balance = host.call_export("Стенд.Остаток", vec![]).unwrap().text().replace('\u{a0}', "");
        assert_eq!(balance, format!("-{}", there.len()));
        there.len()
    }
}
impl Drop for Shop { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let (path, target) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() { copy(&path, &target) } else { std::fs::copy(&path, &target).unwrap(); }
    }
}

#[test]
fn eight_programs_post_at_once() {
    let shop = Shop::new("eight");
    let programs: Vec<Child> = (0..8).map(|_| shop.start("Стенд.Немного")).collect();
    for program in programs {
        let end = program.wait_with_output().unwrap();
        assert!(end.status.success(), "{}", String::from_utf8_lossy(&end.stderr));
    }
    assert_eq!(shop.check(), 8 * 15);
}

#[test]
fn what_is_told_stays_when_programs_are_cut_off() {
    let shop = Shop::new("cut");
    let mut programs: Vec<Child> = (0..3).map(|_| shop.start("Стенд.БезКонца")).collect();
    let start = Instant::now();
    while shop.told().len() < 30 && start.elapsed() < Duration::from_secs(60) { std::thread::sleep(Duration::from_millis(20)) }
    for program in &mut programs { program.kill().unwrap(); program.wait().unwrap(); }
    assert!(shop.told().len() >= 30, "nothing was posted");
    shop.check();
}

#[test]
fn a_commit_waits_for_the_disk_and_the_log_is_long() {
    let shop = Shop::new("settings");
    let base = Db::open(&shop.base().to_string_lossy()).unwrap();
    let number = |name: &str| match base.rows(&format!("PRAGMA {name}"), &[]).unwrap()[0][0] { Sql::Int(n) => n, _ => panic!("{name}") };
    assert_eq!((number("synchronous"), number("wal_autocheckpoint")), (2, 8000));
    // `.cargo/config.toml` has to reach the building of SQLite; who gives flags of his own knows what he does
    assert!(option_env!("LIBSQLITE3_FLAGS").is_some(), "SQLite is built without `fdatasync`");
}
