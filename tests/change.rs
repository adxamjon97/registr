//! A configuration is changed as a person does it: objects, fields, tables. After each step it is read again.
use andoza::bsl_text;
use registr::change::{self, Draft, Part, Way, title_of};
use registr::interp::Interp;
use registr::meta::{self, Kind};
use std::path::{Path, PathBuf};

struct Copy(PathBuf);
impl Drop for Copy { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(name: &str) -> Copy {
    fn go(a: &Path, b: &Path) { std::fs::create_dir_all(b).unwrap(); for e in std::fs::read_dir(a).unwrap().flatten() { if e.path().is_dir() { go(&e.path(), &b.join(e.file_name())) } else { std::fs::copy(e.path(), b.join(e.file_name())).unwrap(); } } }
    let to = std::env::temp_dir().join(format!("registr-change-{name}-{}", std::process::id()));
    go(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo"), &to);
    Copy(to)
}
fn num(d: u32, f: u32) -> Part { Part::Num { digits: d, frac: f, plus: false } }
fn names(d: &Draft, w: Way) -> Vec<String> { d.items(w, "ru").unwrap().into_iter().map(|i| i.name).collect() }

#[test]
fn only_the_change_is_in_the_file() {
    let c = copy("fields");
    let p = change::file(&c.0, Kind::Catalog, "Товары");
    let was = std::fs::read_to_string(&p).unwrap();
    let mut d = Draft::open(&p).unwrap();
    d.add(&[], "Attribute", "ЦенаЗакупки", "ru", &[num(15, 2)]).unwrap();
    d.save().unwrap();
    let now = std::fs::read_to_string(&p).unwrap();
    let lines: Vec<&str> = now.lines().filter(|l| !was.contains(l)).collect();
    assert!(lines.len() == 1 && lines[0].starts_with("\t\t\t<Attribute uuid=") && now.lines().count() == was.lines().count() + 1, "{lines:?}");
    let i = d.items(&[], "ru").unwrap().pop().unwrap();
    assert_eq!((i.title.as_str(), i.types), ("Цена закупки", vec![num(15, 2)]));
    // and it goes without a trace
    d.remove(&[("Attribute", "ЦенаЗакупки")]).unwrap();
    assert_eq!(d.text(), was);
    // properties: one that is there, one that is not, a heading, types
    let w: Way = &[("Attribute", "Единица")];
    d.set(w, "FillChecking", "ShowError").unwrap();
    d.set_words(w, "ToolTip", "ru", "Штука & кг").unwrap();
    d.set_title(w, "ru", "Ед. <изм>").unwrap();
    d.set_title(w, "uz", "Birlik").unwrap();
    d.set_types(w, &[Part::Ref("Catalog".into(), "Единицы".into()), Part::Text { len: 10, fixed: true }, num(3, 0)]).unwrap();
    assert_eq!((d.title(w, "ru").unwrap(), d.title(w, "uz").unwrap(), d.words(w, "ToolTip", "ru").unwrap()), ("Ед. <изм>".into(), "Birlik".into(), "Штука & кг".into()));
    let i = &d.items(&[], "ru").unwrap()[2];
    assert!(i.required && i.types.len() == 3 && i.types[1] == Part::Text { len: 10, fixed: true }, "{i:?}");
    let t = d.text();
    assert!(t.find("<ToolTip>").unwrap() < t.find("<FillChecking>ShowError").unwrap() && t.contains("</v8:Type><v8:Type>xs:string</v8:Type><v8:Type>xs:decimal</v8:Type><v8:StringQualifiers>"), "{t}");
    d.set(&[], "CodeLength", "8").unwrap();
    assert_eq!(d.get(&[], "CodeLength").unwrap(), "8");
    // names that cannot be
    for (n, why) in [("Артикул", "уже есть"), ("артикул", "уже есть"), ("Код", "стандартный"), ("description", "стандартный"), ("1й", "Имя"), ("Два слова", "Имя"), ("", "Введите")] { let x = d.add(&[], "Attribute", n, "ru", &[Part::Bool]).unwrap_err(); assert!(x.contains(why), "{n}: {x}") }
    assert!(d.set_types(w, &[num(5, 9)]).is_err() && d.set_types(w, &[]).is_err());
    // the order and the name
    assert!(d.shift(&[("Attribute", "Цена")], false).unwrap() && !d.shift(&[("Attribute", "Артикул")], false).unwrap());
    d.set(&[("Attribute", "Артикул")], "Name", "КодПоставщика").unwrap();
    assert_eq!(names(&d, &[]), ["КодПоставщика", "Штрихкод", "Цена", "Единица", "Фото"]);
    assert_eq!(d.title(&[("Attribute", "КодПоставщика")], "ru").unwrap(), "Код поставщика");
    d.save().unwrap();
    meta::load(&c.0).unwrap();
    // another program has written the file meanwhile
    std::fs::write(&p, &was).unwrap();
    d.set(&[], "CodeLength", "7").unwrap();
    assert!(d.save().unwrap_err().contains("другой программой"));
    assert_eq!(std::fs::read_to_string(&p).unwrap(), was);
}
#[test]
fn a_new_document_works_in_a_base() {
    let c = copy("objects");
    change::create(&c.0, Kind::Catalog, "Поставщики", "", "ru").unwrap();
    change::create(&c.0, Kind::Accum, "Заказано", "Заказано у поставщиков", "ru").unwrap();
    let p = change::create(&c.0, Kind::Document, "ЗаказПоставщику", "Заказ поставщику", "ru").unwrap();
    for (n, why) in [("ЗаказПоставщику", "уже есть"), ("заказпоставщику", "уже есть"), ("Заказ поставщику", "Имя")] { assert!(change::create(&c.0, Kind::Document, n, "", "ru").unwrap_err().contains(why)) }
    let mut r = Draft::open(&change::file(&c.0, Kind::Accum, "Заказано")).unwrap();
    let goods = Part::Ref("Catalog".into(), "Товары".into());
    r.add(&[], "Dimension", "Товар", "ru", &[goods.clone()]).unwrap();
    r.add(&[], "Resource", "Количество", "ru", &[num(15, 3)]).unwrap();
    // resources stand before dimensions, as the platform writes them
    assert_eq!(names(&r, &[]), ["Количество", "Товар"]);
    r.save().unwrap();
    let mut d = Draft::open(&p).unwrap();
    d.add(&[], "TabularSection", "Товары", "ru", &[]).unwrap();
    d.add(&[], "Attribute", "Поставщик", "ru", &[Part::Ref("Catalog".into(), "Поставщики".into())]).unwrap();
    assert_eq!(names(&d, &[]), ["Поставщик", "Товары"]);
    let t: Way = &[("TabularSection", "Товары")];
    d.add(t, "Attribute", "Товар", "ru", &[goods]).unwrap();
    d.add(t, "Attribute", "Количество", "ru", &[num(15, 3)]).unwrap();
    assert!(d.add(t, "Attribute", "НомерСтроки", "ru", &[Part::Bool]).is_err());
    d.set_list(&[], "RegisterRecords", &["AccumulationRegister.Заказано".into()]).unwrap();
    assert_eq!(d.list(&[], "RegisterRecords").unwrap(), ["AccumulationRegister.Заказано"]);
    d.save().unwrap();
    std::fs::create_dir_all(p.with_extension("").join("Ext")).unwrap();
    std::fs::write(p.with_extension("").join("Ext/ObjectModule.bsl"), bsl_text! {
        |Процедура ОбработкаПроведения(Отказ, Режим)
        |  Движения.Заказано.Записывать = Истина;
        |  Для Каждого С Из Товары Цикл
        |    Д = Движения.Заказано.Добавить(); Д.ВидДвижения = ВидДвиженияНакопления.Приход; Д.Период = Дата; Д.Товар = С.Товар; Д.Количество = С.Количество;
        |  КонецЦикла;
        |КонецПроцедуры
        |
    }).unwrap();
    let m = c.0.join("CommonModules/Торговля/Ext/Module.bsl");
    let code = std::fs::read_to_string(&m).unwrap() + bsl_text! {
        |
        |Функция Проба() Экспорт
        |  Т = Справочники.Товары.СоздатьЭлемент(); Т.Наименование = "Чай"; Т.ОбменДанными.Загрузка = Истина; Т.Записать();
        |  Д = Документы.ЗаказПоставщику.СоздатьДокумент(); Д.Дата = ТекущаяДата(); С = Д.Товары.Добавить(); С.Товар = Т.Ссылка; С.Количество = 5;
        |  Д.Записать(РежимЗаписиДокумента.Проведение);
        |  З = Новый Запрос("ВЫБРАТЬ КоличествоОстаток КАК К ИЗ РегистрНакопления.Заказано.Остатки()"); В = З.Выполнить().Выбрать(); В.Следующий(); Возврат В.К;
        |КонецФункции
        |
    };
    std::fs::write(&m, code).unwrap();
    let i = Interp::open(&c.0, ":memory:").unwrap();
    let v = i.call_export("Торговля.Проба", vec![]).unwrap_or_else(|x| panic!("{x}"));
    assert_eq!(i.text(&v).unwrap(), "5");
    drop(i);
    // another name: XML and code follow
    let code = change::rename(&c.0, Kind::Accum, "Заказано", "ОжидаемыйТовар").unwrap();
    assert_eq!(code.iter().map(|p| p.strip_prefix(&c.0).unwrap().to_string_lossy().replace('\\', "/")).collect::<Vec<_>>(), ["CommonModules/Торговля/Ext/Module.bsl", "Documents/ЗаказПоставщику/Ext/ObjectModule.bsl"]);
    let i = Interp::open(&c.0, ":memory:").unwrap();
    let v = i.call_export("Торговля.Проба", vec![]).unwrap_or_else(|x| panic!("{x}"));
    assert_eq!(i.text(&v).unwrap(), "5");
    drop(i);
    let cfg = meta::load(&c.0).unwrap();
    assert!(cfg.find(Kind::Accum, "ожидаемыйтовар").is_some() && cfg.find(Kind::Accum, "заказано").is_none());
    assert_eq!(Draft::open(&p).unwrap().list(&[], "RegisterRecords").unwrap(), ["AccumulationRegister.ОжидаемыйТовар"]);
    // what is needed is not deleted
    let x = change::delete(&c.0, Kind::Catalog, "Поставщики").unwrap_err();
    assert!(x.contains("ЗаказПоставщику.xml"), "{x}");
    change::delete(&c.0, Kind::Document, "ЗаказПоставщику").unwrap_err();
    let t = std::fs::read_to_string(&m).unwrap();
    std::fs::write(&m, &t[..t.find("\nФункция Проба").unwrap()]).unwrap();
    change::delete(&c.0, Kind::Document, "ЗаказПоставщику").unwrap();
    change::delete(&c.0, Kind::Catalog, "Поставщики").unwrap();
    change::delete(&c.0, Kind::Accum, "ОжидаемыйТовар").unwrap();
    assert_eq!(std::fs::read_to_string(c.0.join("Configuration.xml")).unwrap(), std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo/Configuration.xml")).unwrap());
    assert!(!p.exists() && !p.with_extension("").exists());
}
#[test]
fn a_name_is_not_found_where_it_is_another_thing() {
    let c = copy("names");
    // «Товары» is a catalog and a table of documents
    let v = change::rename(&c.0, Kind::Catalog, "Товары", "Номенклатура").unwrap();
    let has: Vec<String> = v.iter().map(|p| p.strip_prefix(&c.0).unwrap().to_string_lossy().replace('\\', "/")).collect();
    // the cash desk speaks of both: the catalog has another name, the table of the sale keeps its own
    assert_eq!(has, ["CommonForms/Касса/Ext/Form/Module.bsl"]);
    let desk = std::fs::read_to_string(&v[0]).unwrap();
    assert!(desk.contains("Справочник.Номенклатура КАК Товары") && desk.contains("Справочники.Номенклатура.") && desk.contains("Реализация.Товары.Добавить()") && !desk.contains("Справочник.Товары"), "{desk}");
    let d = Draft::open(&change::file(&c.0, Kind::Document, "Реализация")).unwrap();
    assert_eq!(d.items(&[], "ru").unwrap().iter().filter(|i| i.tag == "TabularSection").map(|i| i.name.as_str()).collect::<Vec<_>>(), ["Товары"]);
    assert_eq!(d.types(&[("TabularSection", "Товары"), ("Attribute", "Товар")]).unwrap(), [Part::Ref("Catalog".into(), "Номенклатура".into())]);
    meta::load(&c.0).unwrap();
    assert_eq!(["ЦенаЗакупки", "КодИНН", "НДСПродажи", "Товар", "Дата_Отгрузки"].map(title_of), ["Цена закупки", "Код ИНН", "НДС продажи", "Товар", "Дата отгрузки"]);
}
#[test]
fn a_copy_is_an_object_of_its_own() {
    let c = copy("copy");
    change::copy(&c.0, Kind::Document, "Реализация", "Возврат").unwrap();
    let id = |n: &str| change::id(&Draft::open(&change::file(&c.0, Kind::Document, n)).unwrap()).unwrap();
    assert!(id("Возврат").is_some() && id("Возврат") != id("Реализация"));
    let d = Draft::open(&change::file(&c.0, Kind::Document, "Возврат")).unwrap();
    assert_eq!((d.get(&[], "Name").unwrap(), d.get(&[], "DefaultObjectForm").unwrap()), ("Возврат".into(), "Document.Возврат.Form.ФормаДокумента".into()));
    let i = Interp::open(&c.0, ":memory:").unwrap();
    assert!(i.cfg.find(Kind::Document, "возврат").is_some());
    let (a, b) = (std::fs::read_to_string(c.0.join("Documents/Возврат/Forms/ФормаДокумента/Ext/Form.xml")).unwrap(), std::fs::read_to_string(c.0.join("Documents/Реализация/Forms/ФормаДокумента/Ext/Form.xml")).unwrap());
    assert!(a.contains("DocumentObject.Возврат") && !a.contains("DocumentObject.Реализация") && b.contains("DocumentObject.Реализация"));
    assert!(change::copy(&c.0, Kind::Document, "Реализация", "Возврат").is_err());
}
#[test]
fn a_deleted_object_leaves_roles_and_subsystems() {
    let c = copy("gone");
    let all = |n: &str| change::mentions(&c.0, Kind::Document, n).unwrap();
    assert!(all("Оплата").keys().any(|p| p.starts_with(c.0.join("Roles"))) && all("Оплата").keys().any(|p| p.starts_with(c.0.join("Subsystems"))));
    // the desk of the head asks for payments in its query, the cash desk writes them
    let desks = ["Касса", "РабочийСтолРуководителя"].map(|name| c.0.join(format!("CommonForms/{name}/Ext/Form/Module.bsl")));
    assert_eq!(change::needs(&c.0, Kind::Document, "Оплата").unwrap().into_keys().collect::<Vec<_>>(), desks);
    desks.iter().for_each(|desk| std::fs::write(desk, "").unwrap());
    assert_eq!(change::needs(&c.0, Kind::Document, "Оплата").unwrap().len(), 0);
    let sells: Vec<_> = all("Реализация").into_iter().filter(|(p, _)| !p.starts_with(c.0.join("Documents"))).collect();
    change::delete(&c.0, Kind::Document, "Оплата").unwrap();
    assert_eq!(all("Оплата").len(), 0);
    assert_eq!(all("Реализация").into_iter().collect::<Vec<_>>(), sells);
    Interp::open(&c.0, ":memory:").unwrap();
}
#[test]
fn a_configuration_begins_with_nothing() {
    let d = Copy(std::env::temp_dir().join(format!("registr-change-empty-{}", std::process::id())));
    let root = d.0.join("Моя торговля");
    change::empty(&root, "Моя торговля").unwrap();
    assert!(change::empty(&root, "Моя торговля").unwrap_err().contains("не пустая"));
    let base = d.0.join("b.db").to_string_lossy().into_owned();
    Interp::open(&root, &base).unwrap();
    change::create(&root, Kind::Catalog, "Товары", "", "ru").unwrap();
    let i = Interp::open(&root, &base).unwrap();
    assert!(i.cfg.find(Kind::Catalog, "товары").is_some());
}
