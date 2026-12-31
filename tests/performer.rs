//! `Задача.Имя.ЗадачиПоИсполнителю`: whose a task is by the register of addressing.
use andoza::text;
use registr::{interp::Interp, value::Value};
use std::path::{Path, PathBuf};

struct Folder(PathBuf);
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
fn copy(from: &Path, to: &Path) { std::fs::create_dir_all(to).unwrap(); for e in std::fs::read_dir(from).unwrap().flatten() { let t = to.join(e.file_name()); if e.path().is_dir() { copy(&e.path(), &t) } else { std::fs::copy(e.path(), t).unwrap(); } } }
fn change(f: &Path, a: &str, b: &str) { let t = std::fs::read_to_string(f).unwrap(); assert!(t.contains(a), "{f:?}: {a}"); std::fs::write(f, t.replacen(a, b, 1)).unwrap() }
/// An empty base: in memory, or with `REGISTR_PG=postgres://…` a new schema of that PostgreSQL database.
fn address() -> String {
    #[cfg(feature = "postgres")]
    if let Ok(url) = std::env::var("REGISTR_PG") {
        let s = format!("performer_{}", std::process::id());
        postgres::Client::connect(&url, postgres::NoTls).unwrap().batch_execute(&format!("DROP SCHEMA IF EXISTS {s} CASCADE; CREATE SCHEMA {s}")).unwrap();
        return format!("{url}{}options=-csearch_path%3D{s}", if url.contains('?') { "&" } else { "?" });
    }
    ":memory:".into()
}

#[test]
fn tasks_go_to_a_person_and_to_his_role() {
    let d = Folder(std::env::temp_dir().join(format!("registr-performer-{}", std::process::id())));
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/kinds"), &d.0);
    let role = |tag: &str, n: u32, name: &str, ty: &str, more: &str| format!("<{tag} uuid=\"e0000000-0000-4000-8000-00000000000{n}\"><Properties><Name>{name}</Name><Type><v8:Type>{ty}</v8:Type></Type>{more}</Properties></{tag}>");
    let task = d.0.join("Tasks/Поручение.xml");
    change(&task, "<DescriptionLength>100</DescriptionLength>", "<DescriptionLength>100</DescriptionLength><Addressing>InformationRegister.Исполнители</Addressing><MainAddressingAttribute>Task.Поручение.AddressingAttribute.Исполнитель</MainAddressingAttribute><CurrentPerformer>SessionParameter.ТекущийКлиент</CurrentPerformer>");
    change(&task, "<v8:Type>cfg:CatalogRef.Клиенты</v8:Type></Type>", "<v8:Type>cfg:CatalogRef.Клиенты</v8:Type></Type><AddressingDimension>InformationRegister.Исполнители.Dimension.Кто</AddressingDimension>");
    change(&task, "</ChildObjects>", &format!("{}</ChildObjects>", role("AddressingAttribute", 1, "Роль", "xs:string", "<AddressingDimension>InformationRegister.Исполнители.Dimension.Какая</AddressingDimension>")));
    let head = std::fs::read_to_string(&task).unwrap();
    let head = &head[..head.find("<Task").unwrap()];
    std::fs::write(d.0.join("InformationRegisters/Исполнители.xml"), format!("{head}<InformationRegister uuid=\"e0000000-0000-4000-8000-000000000002\"><Properties><Name>Исполнители</Name><InformationRegisterPeriodicity>Nonperiodical</InformationRegisterPeriodicity><WriteMode>Independent</WriteMode></Properties><ChildObjects>{}{}</ChildObjects></InformationRegister></MetaDataObject>",
        role("Dimension", 3, "Кто", "cfg:CatalogRef.Клиенты", ""), role("Dimension", 4, "Какая", "xs:string", "").replace("xs:string</v8:Type>", "xs:string</v8:Type><v8:StringQualifiers><v8:Length>20</v8:Length></v8:StringQualifiers>"))).unwrap();
    change(&task, "xs:string</v8:Type></Type><Addr", "xs:string</v8:Type><v8:StringQualifiers><v8:Length>20</v8:Length></v8:StringQualifiers></Type><Addr");
    let i = Interp::open(&d.0, &address()).unwrap();
    let run = |t: &str| i.call_export("Код.Пуск", vec![Value::str(t)]).map(|v| i.text(&v).unwrap()).unwrap_or_else(|x| panic!("{x}"));
    run(text! {
        |Для Каждого Имя Из СтрРазделить("Анна,Борис", ",") Цикл К = Справочники.Клиенты.СоздатьЭлемент(); К.Наименование = Имя; К.ОбменДанными.Загрузка = Истина; К.Записать(); КонецЦикла;
        |        А = Справочники.Клиенты.НайтиПоНаименованию("Анна"); Б = Справочники.Клиенты.НайтиПоНаименованию("Борис"); Нет = Справочники.Клиенты.ПустаяСсылка();
        |        З = РегистрыСведений.Исполнители.СоздатьМенеджерЗаписи(); З.Кто = А; З.Какая = "кассир"; З.Записать();
        |        Для Каждого С Из СтрРазделить("ей,ему,кассиру,взял Борис,сторожу", ",") Цикл
        |            Т = Задачи.Поручение.СоздатьЗадачу(); Т.Дата = ТекущаяДата(); Т.Наименование = С;
        |            Т.Исполнитель = ?(С = "ей", А, ?(С = "ему" Или С = "взял Борис", Б, Нет)); Т.Роль = ?(С = "сторожу", "сторож", ?(С = "кассиру" Или С = "взял Борис", "кассир", "")); Т.Записать();
        |        КонецЦикла; ПараметрыСеанса.ТекущийКлиент = А;
    });
    let list = |args: &str| run(&format!("З = Новый Запрос(\"ВЫБРАТЬ Т.Наименование КАК Н, Т.Ссылка ИЗ Задача.Поручение.ЗадачиПоИсполнителю({args}) КАК Т УПОРЯДОЧИТЬ ПО Н\"); З.УстановитьПараметр(\"Кто\", Справочники.Клиенты.НайтиПоНаименованию(\"Борис\")); Р = СтрСоединить(З.Выполнить().Выгрузить().ВыгрузитьКолонку(\"Н\"), \",\");"));
    assert_eq!([list(""), list("&Кто"), list(", Наименование <> \"\"ей\"\"")], ["ей,кассиру", "взял Борис,ему", "кассиру"]);
}
