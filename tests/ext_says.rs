//! What an extension changes, in words, and the functions that the window of extensions calls.
use andoza::bsl_text;
use registr::ext::Parcel;
use registr::ext_code::Hook;
use registr::ext_says::{changes, counted, trouble, Change, What};
use registr::interp::Interp;
use registr::tr::within;
use std::fs::{create_dir_all, write};
use std::path::{Path, PathBuf};

const NS: &str = r#"xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable" version="2.18""#;
struct Dir(PathBuf);
impl Drop for Dir { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
impl Dir {
    fn new() -> Self {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let d = std::env::temp_dir().join(format!("registr-says-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        std::env::set_var("REGISTR_CACHE", std::env::temp_dir().join(format!("registr-says-cache-{}", std::process::id())));
        Self(d)
    }
    fn put(&self, p: &str, t: &str) { let p = self.0.join(p); create_dir_all(p.parent().unwrap()).unwrap(); write(p, t).unwrap() }
    /// An object: with `belongs` it is taken from the configuration.
    fn object(&self, p: &str, tag: &str, belongs: bool, parts: &str) {
        let name = Path::new(p).file_stem().unwrap().to_str().unwrap();
        let own = if belongs { "<ObjectBelonging>Adopted</ObjectBelonging>" } else { "" };
        // the configuration does not load with an object that has no number
        let id = name.bytes().fold(7u64, |h, b| (h * 31 + u64::from(b)) & 0xffff_ffff);
        self.put(p, &format!("<MetaDataObject {NS}><{tag} uuid=\"6c1f0a52-0000-4000-8000-{id:012x}\"><Properties>{own}<Name>{name}</Name></Properties><ChildObjects>{parts}</ChildObjects></{tag}></MetaDataObject>"));
    }
    fn about(&self, name: &str, version: &str) { self.put("Configuration.xml", &format!("<MetaDataObject {NS}><Configuration><Properties><ObjectBelonging>Adopted</ObjectBelonging><Name>{name}</Name><ConfigurationExtensionPurpose>Patch</ConfigurationExtensionPurpose><Version>{version}</Version></Properties><ChildObjects/></Configuration></MetaDataObject>")) }
}
fn sample() -> Dir {
    let d = Dir::new();
    d.about("КассаПравка", "1.0.3");
    d.object("CommonModules/Касса.xml", "CommonModule", true, "");
    d.put("CommonModules/Касса/Ext/Module.bsl", bsl_text! {
        |&Вместо("ЗакрытьЧек")
        |Процедура К_ЗакрытьЧек()
        |КонецПроцедуры
        |&ИзменениеИКонтроль("Итог")
        |Функция К_Итог()
        |КонецФункции
        |Процедура К_Своя()
        |КонецПроцедуры
        |
    });
    // taken only to be named
    d.object("CommonModules/Общие.xml", "CommonModule", true, "");
    d.put("CommonModules/Общие/Ext/Module.bsl", "\n");
    let part = |tag: &str, own: &str, name: &str, inner: &str| format!("<{tag}><Properties>{own}<Name>{name}</Name></Properties>{inner}</{tag}>");
    let taken = "<ObjectBelonging>Adopted</ObjectBelonging>";
    let goods = part("TabularSection", taken, "Товары", &format!("<ChildObjects>{}</ChildObjects>", part("Attribute", "", "Возврат", "")));
    d.object("Documents/Реализация.xml", "Document", true, &format!("{}{}{goods}<Form>ФормаДокумента</Form>", part("Attribute", "", "Кассир", ""), part("Attribute", taken, "Склад", "")));
    d.put("Documents/Реализация/Ext/ObjectModule.bsl", bsl_text! {
        |&После("ПриЗаписи")
        |Процедура К_ПриЗаписи(Отказ)
        |КонецПроцедуры
        |
    });
    d.object("Documents/Реализация/Forms/ФормаДокумента.xml", "Form", true, "");
    let old = r#"<ChildItems><InputField name="Склад" id="1"/></ChildItems>"#;
    let new = r#"<Events><Event name="OnOpen" callType="After">К_ПриОткрытии</Event></Events><ChildItems><InputField name="Склад" id="1"/><InputField name="Возврат" id="2"/></ChildItems>"#;
    d.put("Documents/Реализация/Forms/ФормаДокумента/Ext/Form.xml", &format!(r#"<Form xmlns="http://v8.1c.ru/8.3/xcf/logform">{new}<BaseForm>{old}</BaseForm></Form>"#));
    d.object("Documents/Реализация/Forms/Пустая.xml", "Form", true, "");
    d.put("Documents/Реализация/Forms/Пустая/Ext/Form.xml", &format!(r#"<Form xmlns="http://v8.1c.ru/8.3/xcf/logform">{old}<BaseForm>{old}</BaseForm></Form>"#));
    for n in ["ПоРегионам", "ПоДням"] { d.object(&format!("Reports/{n}.xml"), "Report", false, ""); d.put(&format!("Reports/{n}/Ext/ObjectModule.bsl"), "Процедура А()\nКонецПроцедуры\n"); }
    d.object("InformationRegisters/Возвраты.xml", "InformationRegister", false, "");
    d.object("Roles/Кассир.xml", "Role", true, "");
    d.put("Roles/Кассир/Ext/Rights.xml", "<Rights/>");
    d
}
fn lines(all: &[Change]) -> Vec<String> { all.iter().map(|c| format!("{} | {} | {}", c.title(), c.name, c.words())).collect() }

#[test]
fn changes_are_told_in_words() {
    let d = sample();
    let all = changes(&d.0).unwrap();
    assert_eq!(lines(&all), [
        "Общий модуль | Касса | вместо ЗакрытьЧек, правка внутри Итог, добавлено: метод «К_Своя»",
        "Документ | Реализация | добавлено: реквизит «Кассир», «Товары.Возврат», после записи",
        "Регистр сведений | Возвраты | новый объект",
        "Отчет | ПоДням | новый объект",
        "Отчет | ПоРегионам | новый объект",
        "Роль | Кассир | изменены права",
        "Форма | Реализация.ФормаДокумента | после события ПриОткрытии, добавлено: поле «Возврат»",
    ]);
    assert_eq!(all[0].what[0], What::Method { how: Hook::Around, name: "ЗакрытьЧек".into() });
    assert_eq!(counted(&all), "2 модуля, 1 форма, 2 отчёта, 1 регистр, 1 роль");
}
#[test]
fn an_extension_goes_in_and_out_of_a_base() {
    let (d, at) = (sample(), Dir::new());
    create_dir_all(&at.0).unwrap();
    let base = at.0.join("base.db");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cfg");
    let i = Interp::open(&root, &base.to_string_lossy()).unwrap();
    assert!(i.extends());
    assert_eq!(i.add_extension(&Parcel::read(&d.0).unwrap(), "").unwrap(), None);
    let x = i.extensions().unwrap().remove(0);
    assert_eq!((&*x.name, &*x.version, x.active, x.safe), ("КассаПравка", "1.0.3", true, true));

    // another thread looks at it; the configuration of the tests has none of these objects
    let review = i.extensions_review().unwrap();
    let seen = std::thread::spawn(move || review.run()).join().unwrap().remove(0);
    assert_eq!((seen.id.as_str(), seen.changes.unwrap().len()), (&*x.id, 7));
    let said: Vec<_> = seen.notes.iter().map(trouble).collect();
    assert!(said.contains(&"Документ Реализация: в конфигурации нет такого объекта, расширение к нему не применено".to_string()), "{said:?}");

    i.switch_extension(&x.id, false, false).unwrap();
    let off = i.extensions().unwrap().remove(0);
    assert!(!off.active && !off.safe);
    assert!(i.extensions_review().unwrap().run()[0].notes.is_empty());

    // what was saved to a file comes back; a new version keeps the switches
    let file = at.0.join("копия.zip");
    write(&file, i.extension_file(&x.id).unwrap()().unwrap()).unwrap();
    d.about("КассаПравка", "1.0.4");
    assert_eq!(i.add_extension(&Parcel::read(&d.0).unwrap(), "").unwrap(), Some("1.0.3".into()));
    assert!(!i.extensions().unwrap()[0].active);
    i.remove_extension(&x.id).unwrap();
    assert!(i.extensions().unwrap().is_empty() && i.remove_extension(&x.id).is_err());
    i.add_extension(&Parcel::read(&file).unwrap(), "").unwrap();
    assert_eq!(i.extensions().unwrap()[0].version, "1.0.3");
    assert!(i.extensions_by_words(&["what", "КассаПравка"]).unwrap().starts_with("Общий модуль\tКасса\tвместо ЗакрытьЧек"));
}
#[test]
fn a_file_that_is_not_an_extension_is_refused() {
    let at = Dir::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cfg");
    at.put("пусто/файл.txt", "");
    assert!(Parcel::read(&at.0.join("пусто")).err().unwrap().contains("Configuration.xml"));
    assert!(Parcel::read(&root).is_err());
}
#[test]
fn a_cfe_without_the_converter_says_what_is_missing() {
    let at = Dir::new();
    at.put("файл.cfe", "не настоящий");
    std::env::set_var("REGISTR_EDTCONV", at.0.join("нет-такой"));
    let x = Parcel::read(&at.0.join("файл.cfe")).err().unwrap();
    std::env::remove_var("REGISTR_EDTCONV");
    assert!(x.contains("edtconv"), "{x}");
}
#[test]
fn another_language_has_its_own_words() {
    let c = Change { kind: "Документ".into(), name: "Реализация".into(), what: vec![What::Method { how: Hook::After, name: "ПриЗаписи".into() }], modules: 1 };
    assert_eq!(within("uz", || (c.title(), c.words(), counted(&[c.clone()]))), ("Hujjat".into(), "yozişdan keyin".into(), "1 modul".into()));
}
