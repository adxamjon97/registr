//! `Диаграмма` of the language and `ПолеДиаграммы` of a form.
use andoza::bsl_text;
use registr::board::board;
use registr::chart::{Form, View};
use registr::form::form;
use registr::interp::Interp;
use registr::objects::Obj;
use registr::value::Value;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Base { i: Interp, dir: PathBuf }
impl Drop for Base { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.dir); } }
impl std::ops::Deref for Base { type Target = Interp; fn deref(&self) -> &Interp { &self.i } }
const NS: &str = "xmlns=\"http://v8.1c.ru/8.3/MDClasses\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\"";
/// A common form with a chart, `code` is its module; `module`: of the server.
fn base(module: &str, code: &str) -> Base {
    static NO: AtomicUsize = AtomicUsize::new(1);
    let d = std::env::temp_dir().join(format!("registr-diagram-{}-{}", std::process::id(), NO.fetch_add(1, Ordering::SeqCst)));
    let put = |name: &str, text: &str| { let p = d.join(name); std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, text).unwrap() };
    put("CommonModules/Код.xml", &format!("<MetaDataObject {NS}><CommonModule uuid=\"5b0c7f1a-3c52-4f0e-9d5e-000000000001\"><Properties><Name>Код</Name><Server>true</Server></Properties></CommonModule></MetaDataObject>"));
    put("CommonModules/Код/Ext/Module.bsl", module);
    put("CommonForms/Окно.xml", &format!("<MetaDataObject {NS}><Form uuid=\"5b0c7f1a-3c52-4f0e-9d5e-000000000002\"><Properties><Name>Окно</Name><FormType>Managed</FormType></Properties></Form></MetaDataObject>"));
    put("CommonForms/Окно/Ext/Form.xml", "<Form xmlns=\"http://v8.1c.ru/8.3/xcf/logform\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\"><Events><Event name=\"OnCreateAtServer\">ПриСозданииНаСервере</Event></Events><ChildItems><ChartField name=\"График\" id=\"1\"><DataPath>График</DataPath><Width>40</Width><Height>12</Height><Events><Event name=\"Selection\">Выбран</Event><Event name=\"DetailProcessing\">Расшифрован</Event></Events></ChartField></ChildItems><Attributes><Attribute name=\"График\" id=\"1\"><Type><v8:Type xmlns:d5p1=\"http://v8.1c.ru/8.2/data/chart\">d5p1:Chart</v8:Type></Type></Attribute><Attribute name=\"Сказано\" id=\"2\"><Type><v8:Type>xs:string</v8:Type></Type></Attribute></Attributes><Commands><Command name=\"Еще\" id=\"1\"><Action>Еще</Action></Command></Commands></Form>");
    put("CommonForms/Окно/Ext/Form/Module.bsl", code);
    Base { i: Interp::open(&d, ":memory:").unwrap(), dir: d }
}
fn said(i: &Interp, name: &str) -> String { i.text(&i.call_export(name, vec![]).unwrap()).unwrap() }
fn open(i: &Interp) -> Rc<Obj> { let f = i.create_form("ОбщаяФорма.Окно", &Value::Undefined).unwrap().unwrap(); i.show_form(&f).unwrap(); f }

#[test]
fn a_module_fills_a_chart() {
    let i = base(bsl_text! {
        |
        |Функция Новая() Экспорт
        |  Д = Новый Диаграмма;
        |  Д.Обновление = Ложь;
        |  Д.ТипДиаграммы = ТипДиаграммы.График;
        |  Д.ОбластьЗаголовка.Текст = "Продажи";
        |  Сумма = Д.УстановитьСерию("Сумма");
        |  Для Н = 1 По 3 Цикл
        |    Точка = Д.Точки.Добавить(Н);
        |    Точка.Текст = "День " + Н;
        |    Д.УстановитьЗначение(Точка, Сумма, Н * 10, "р" + Н, "подсказка " + Н);
        |  КонецЦикла;
        |  Д.Обновление = Истина;
        |  Возврат Д;
        |КонецФункции
        |Функция Части() Экспорт
        |  Д = Новая();
        |  О = "" + ТипЗнч(Д) + (ТипЗнч(Д) = Тип("Диаграмма")) + Д.Серии.Количество() + Д.Точки.Количество();
        |  О = О + (Д.УстановитьТочку(2) = Д.Точки[1]) + (Д.Точки.Найти(5) = Неопределено) + Д.Точки.Индекс(Д.Точки.Найти(3));
        |  З = Д.ПолучитьЗначение(1, 0);
        |  О = О + З.Значение + З.Расшифровка + З.Подсказка;
        |  З = Д.ПолучитьЗначение(Д.Точки[0], Д.Серии[0]);
        |  З.Значение = 7;
        |  О = О + Д.ПолучитьЗначение(0, 0).Значение;
        |  Д.Точки.Удалить(Д.Точки[0]);
        |  Для Каждого Точка Из Д.Точки Цикл О = О + " " + Точка.Текст + "/" + Точка.Значение; КонецЦикла;
        |  О = О + Д.ПолучитьЗначение(0, 0).Значение;
        |  Д.Серии[0].Цвет = Новый Цвет(1, 2, 3);
        |  Д.ОтображатьЛегенду = Ложь;
        |  Д.АвтоТранспонирование = Истина;
        |  О = О + Д.ОтображатьЗаголовок + Д.ОтображатьЛегенду + Д.АвтоТранспонирование;
        |  Д.Очистить();
        |  Возврат О + Д.Точки.Количество() + Д.Серии.Количество();
        |КонецФункции
        |Функция ИзТаблицы() Экспорт
        |  Т = Новый ТаблицаЗначений;
        |  Т.Колонки.Добавить("Товар");
        |  Т.Колонки.Добавить("Сумма", , "Сумма, сум");
        |  Т.Колонки.Добавить("Количество");
        |  Для Н = 1 По 2 Цикл С = Т.Добавить(); С.Товар = "Т" + Н; С.Сумма = Н * 5; С.Количество = ?(Н = 1, Неопределено, 1); КонецЦикла;
        |  Д = Новый Диаграмма;
        |  Д.ИсточникДанных = Т;
        |  О = "" + Д.Серии[0].Текст + Д.Точки[1].Текст + Д.ПолучитьЗначение(1, 0).Значение + (Д.ПолучитьЗначение(0, 1).Значение = Неопределено);
        |  Д.СерииВСтроках = Истина;
        |  Возврат О + Д.Серии[1].Текст + Д.Точки.Количество() + Д.ПолучитьЗначение(0, 1).Значение;
        |КонецФункции
        |Функция Чужая() Экспорт
        |  Д = Новая();
        |  Попытка
        |    Д.УстановитьЗначение(Новый("Диаграмма").Точки.Добавить(1), 0, 1);
        |  Исключение
        |    Возврат КраткоеПредставлениеОшибки(ИнформацияОбОшибке());
        |  КонецПопытки;
        |КонецФункции
        |Функция Английская() Экспорт
        |  Д = Новый Chart;
        |  Д.ChartType = ТипДиаграммы.Гистограмма;
        |  Д.SetValue(Д.SetPoint("a"), Д.SetSeries("b"), 4);
        |  Возврат Д.GetValue(0, 0).Value;
        |КонецФункции
        |
    }, "");
    assert_eq!(said(&i, "Код.Части"), "ДиаграммаДа13ДаДа220р2подсказка 27 День 2/2 День 3/320ДаНетДа00");
    assert_eq!(said(&i, "Код.ИзТаблицы"), "Сумма, сумТ210ДаТ2210");
    assert!(said(&i, "Код.Чужая").starts_with("Точка не принадлежит диаграмме"));
    assert_eq!(said(&i, "Код.Английская"), "4");
    // what is drawn: the points in the order of the module, whatever a person has chosen
    let b = board(&i.call_export("Код.Новая", vec![]).unwrap()).unwrap();
    let c = i.plotted(&b);
    assert_eq!((c.form, c.title.as_str(), c.points.len(), b.tip(1, 0).as_str()), (Form::Line, "Продажи", 3, "подсказка 2"));
    let s = c.show(Some(&View { form: Some(Form::Bar), ..Default::default() }));
    assert_eq!(s.points.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["День 1", "День 2", "День 3"]);
}
#[test]
fn a_form_keeps_its_chart_and_hears_of_clicks() {
    let i = base("", bsl_text! {
        |
        |&НаСервере
        |Процедура ПриСозданииНаСервере(Отказ, СтандартнаяОбработка)
        |  График.ТипДиаграммы = ТипДиаграммы.Гистограмма;
        |  График.УстановитьЗначение(График.УстановитьТочку("Пн"), График.УстановитьСерию("Сумма"), 5, "понедельник");
        |КонецПроцедуры
        |&НаКлиенте
        |Процедура Еще(Команда)
        |  ЕщеНаСервере();
        |  Сказано = График.Точки.Количество();
        |КонецПроцедуры
        |&НаСервере
        |Процедура ЕщеНаСервере()
        |  График.УстановитьЗначение(График.УстановитьТочку("Вт"), 0, 6);
        |  Элементы.График.Высота = 20;
        |КонецПроцедуры
        |&НаКлиенте
        |Процедура Выбран(Элемент, Значение, СтандартнаяОбработка)
        |  Сказано = Элемент.Имя + Значение.Точка.Текст + Значение.Серия.Текст + Значение.Значение;
        |  СтандартнаяОбработка = Значение.Точка.Текст = "Пн";
        |КонецПроцедуры
        |&НаКлиенте
        |Процедура Расшифрован(Элемент, Расшифровка, СтандартнаяОбработка)
        |  Сказано = Сказано + " " + Расшифровка;
        |  СтандартнаяОбработка = Ложь;
        |КонецПроцедуры
        |
    });
    let f = open(&i);
    let k = form(&f).items.borrow().iter().position(|x| x.low == "график").unwrap();
    let said = || i.text(&i.path_value(&f, "сказано").unwrap()).unwrap();
    assert_eq!((form(&f).items.borrow()[k].width, form(&f).items.borrow()[k].height), (40.0, 12.0));
    assert_eq!(i.plotted(&i.chart_in(&f, k).unwrap()).points, ["Пн"]);
    i.command(&f, "Form.Command.Еще").unwrap();
    assert_eq!((said().as_str(), form(&f).items.borrow()[k].height), ("2", 20.0));
    i.open_part(&f, k, 0, 0).unwrap();
    assert_eq!(said(), "ГрафикПнСумма5 понедельник");
    i.open_part(&f, k, 1, 0).unwrap();
    assert_eq!(said(), "ГрафикВтСумма6");
    i.open_part(&f, k, 9, 0).unwrap();
}
/// The desk of a head: it stands on the first page, has numbers on its cards, and opens fast.
#[test]
fn the_desk_of_the_shop() {
    let i = Interp::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo"), ":memory:").unwrap();
    let h = i.home().unwrap().unwrap();
    assert_eq!(h.columns[0][0].form, "CommonForm.РабочийСтолРуководителя");
    let f = i.create_form(&h.columns[0][0].form, &Value::Undefined).unwrap().unwrap();
    let n = |p: &str| i.path_value(&f, p).unwrap();
    for p in ["продажисегодня", "чековсегодня", "деньги", "долги"] { assert!(matches!(n(p), Value::Num(x) if x.is_zero()), "{p}") }
    // a day without sales is a zero, not a hole
    let c = i.plotted(&board(&n("продажизанеделю")).unwrap());
    assert_eq!((c.points.len(), c.series.len()), (7, 1));
}
/// `REGISTR_SHOP=copy.db cargo test --release --test diagram -- --ignored --nocapture`: how long the desk opens.
#[test]
#[ignore = "needs a base of examples/savdo"]
fn how_fast_the_desk_opens() {
    let i = Interp::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/savdo"), &std::env::var("REGISTR_SHOP").unwrap()).unwrap();
    for _ in 0..5 { let t = std::time::Instant::now(); i.create_form("ОбщаяФорма.РабочийСтолРуководителя", &Value::Undefined).unwrap().unwrap(); println!("{:?}", t.elapsed()) }
}
