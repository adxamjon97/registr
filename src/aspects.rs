//! Properties of forms and of their elements that modules read and write and that our window does not draw, or draws in its own way: they hold what the file of the form says and what the module puts.
//! Conditional appearance of a form and of a list is held too, as parts of `dcs.rs`; it is not drawn yet.
use crate::text::Text;
use crate::dcs::{part_of, Part};
use crate::form::{form, Form, Item};
use crate::interp::{struct_put, Interp, Res};
use crate::meta::child;
use crate::objects::Obj;
use crate::value::Value;
use std::cell::RefCell;
use std::rc::Rc;

/// Both names and what is there before anything is said: `да`, `нет`, `0`, a text in quotes, `-` for `Неопределено`, else a value of a system enumeration.
type Aspect = (&'static str, &'static str, &'static str);
const OF_FORM: [Aspect; 35] = [
    ("ТипФормыОтчета", "ReportFormType", "ТипФормыОтчета.Основная"),
    ("ПредставлениеТекущегоВарианта", "CurrentVariantPresentation", "\""), ("ВариантМодифицирован", "VariantModified", "нет"), ("КлючТекущихПользовательскихНастроек", "CurrentUserSettingsKey", "\""), ("ПредставлениеТекущихПользовательскихНастроек", "CurrentUserSettingsPresentation", "\""),
    ("ПользовательскиеНастройкиМодифицированы", "UserSettingsModified", "нет"), ("РежимОтображенияРезультата", "ReportResultViewMode", "РежимОтображенияРезультатаОтчета.Авто"),
    ("АвтоЗаголовок", "AutoTitle", "да"),
    ("КлючТекущегоВарианта", "CurrentVariantKey", "\""),
    ("КлючНазначенияИспользования", "PurposeUseKey", "\""), ("КлючСохраненияПоложенияОкна", "WindowOptionsKey", "\""), ("КнопкаПоУмолчанию", "DefaultButton", "-"), ("ПоложениеКоманднойПанели", "CommandBarLocation", "ПоложениеКоманднойПанелиФормы.Авто"),
    ("РежимОткрытияОкна", "WindowOpeningMode", "РежимОткрытияОкнаФормы.Независимый"), ("АвтоматическоеСохранениеДанныхВНастройках", "AutoSaveDataInSettings", "АвтоматическоеСохранениеДанныхФормыВНастройках.НеИспользовать"), ("СохранениеДанныхВНастройках", "SaveDataInSettings", "СохранениеДанныхФормыВНастройках.НеИспользовать"),
    ("ПроверятьЗаполнениеАвтоматически", "AutoFillCheck", "да"), ("Масштаб", "Scale", "0"), ("ВариантМасштаба", "ScalingMode", "ВариантМасштабаФормы.Авто"), ("ВертикальнаяПрокрутка", "VerticalScroll", "ВертикальнаяПрокруткаФормы.Авто"), ("Ширина", "Width", "0"), ("Высота", "Height", "0"),
    ("Окно", "Window", "-"), ("ИсходныйКлючЗаписи", "SourceRecordKey", "-"), ("ЗакрыватьПриЗакрытииВладельца", "CloseOnOwnerClose", "нет"), ("АвтоНавигационнаяСсылка", "AutoURL", "да"), ("ОтображениеКоманднойПанели", "CommandBarRepresentation", "-"), ("Группировка", "Group", "ГруппировкаПодчиненныхЭлементовФормы.Вертикальная"),
    ("ВыравниваниеЭлементовИЗаголовков", "ChildItemsAlign", "ВариантВыравниванияЭлементовИЗаголовков.Авто"), ("ШиринаПодчиненныхЭлементов", "ChildItemsWidth", "ШиринаПодчиненныхЭлементовФормы.Авто"), ("СворачиваниеЭлементовПоВажности", "CollapseItemsByImportance", "СворачиваниеЭлементовФормыПоВажности.Авто"),
    ("АдаптивныйРежим", "AdaptiveMode", "-"), ("СоставКоманд", "CommandSet", "-"), ("ИспользоватьДляФормПапок", "UseForFoldersAndItems", "-"), ("ГоризонтальныйИнтервал", "HorizontalSpacing", "-"),
];
const OF_ITEM: [Aspect; 122] = [ ("СвязьПоТипу", "TypeLink", "-"), ("СвязиПараметровВыбора", "ChoiceParameterLinks", "-"), ("ФормаВыбора", "ChoiceForm", "\""),
    ("СочетаниеКлавиш", "Shortcut", "-"),
    ("НачалоПериодаОтображения", "BeginOfRepresentationPeriod", "-"), ("КонецПериодаОтображения", "EndOfRepresentationPeriod", "-"), ("ШиринаВМесяцах", "WidthInMonths", "0"), ("ВысотаВМесяцах", "HeightInMonths", "0"), ("ОтображатьТекущуюДату", "ShowCurrentDate", "да"), ("ОтображатьПанельМесяцев", "ShowMonthsPanel", "нет"),
    ("ПоискПриВводе", "SearchOnInput", "ПоискВТаблицеПриВводе.Авто"), ("ТекстНевыбраннойКартинки", "NonselectedPictureText", "\""), ("ОтображатьПроценты", "ShowPercent", "нет"), ("РасширенноеРедактированиеМножественныхЗначений", "ExtendedEditMultipleValues", "нет"),
    ("ОтображатьИменаСтрокИКолонок", "ShowRowAndColumnNames", "нет"), ("ОтображатьИменаЯчеек", "ShowCellNames", "нет"),
    ("РедактированиеТекста", "TextEdit", "да"),
    ("РазрешитьИзменениеСостава", "EnableContentChange", "да"), ("ДоступныеТипы", "AvailableTypes", "-"), ("Рамка", "Border", "-"), ("Период", "Period", "-"),
    ("СпособПеретаскиванияФайлов", "FileDragMode", "СпособПеретаскиванияФайлов.КакСсылкаНаФайл"),
    ("ТриСостояния", "ThreeState", "нет"), ("ГоризонтальныйИнтервал", "HorizontalSpacing", "-"),
    ("ВысотаСпискаВыбора", "DropListHeight", "0"), ("ГоризонтальнаяПолосаПрокрутки", "HorizontalScrollBar", "ИспользованиеПолосыПрокрутки.ИспользоватьАвтоматически"), ("ВертикальнаяПолосаПрокрутки", "VerticalScrollBar", "ИспользованиеПолосыПрокрутки.ИспользоватьАвтоматически"), ("МножественныйВыбор", "MultipleChoice", "нет"), ("ВертикальныйИнтервал", "VerticalSpacing", "-"),
    ("ТекстРедактирования", "EditText", "\""), ("ОтображениеСтраниц", "PagesRepresentation", "ОтображениеСтраницФормы.ЗакладкиСверху"), ("РежимВыбора", "ChoiceMode", "нет"), ("РежимВыделения", "SelectionMode", "РежимВыделенияТаблицы.Множественный"), ("РежимВыделенияСтроки", "RowSelectionMode", "РежимВыделенияСтрокиТаблицы.Ячейка"),
    ("ВысотаВСтрокахТаблицы", "HeightInTableRows", "0"), ("ВысотаЗаголовка", "TitleHeight", "0"), ("ВысотаШапки", "HeaderHeight", "0"), ("ВысотаПодвала", "FooterHeight", "0"), ("КартинкаКнопкиВыбора", "ChoiceButtonPicture", "-"), ("КартинкаШапки", "HeaderPicture", "-"), ("КартинкаЗначений", "ValuesPicture", "-"), ("КартинкаСтрок", "RowsPicture", "-"),
    ("ГоризонтальноеПоложениеВГруппе", "GroupHorizontalAlign", "ГоризонтальноеПоложениеЭлемента.Авто"), ("ВертикальноеПоложениеВГруппе", "GroupVerticalAlign", "ВертикальноеПоложениеЭлемента.Авто"), ("ГоризонтальныеЛинии", "HorizontalLines", "да"), ("ВертикальныеЛинии", "VerticalLines", "да"), ("ЧередованиеЦветовСтрок", "UseAlternationRowColor", "нет"),
    ("НачальноеОтображениеДерева", "InitialTreeView", "НачальноеОтображениеДерева.НеРаскрывать"), ("НачальноеОтображениеСписка", "InitialListView", "НачальноеОтображениеСписка.Авто"), ("ГиперссылкаЯчейки", "CellHyperlink", "нет"), ("КнопкаРегулирования", "SpinButton", "-"), ("КнопкаСоздания", "CreateButton", "-"), ("КнопкаВыпадающегоСписка", "DropListButton", "-"),
    ("КнопкаСпискаВыбора", "ChoiceListButton", "-"), ("КнопкаОткрытия", "OpenButton", "-"), ("ОтображатьВШапке", "ShowInHeader", "да"), ("ОтображатьВПодвале", "ShowInFooter", "да"), ("ОбновлениеТекстаРедактирования", "EditTextUpdate", "ОбновлениеТекстаРедактирования.Авто"), ("ОтображениеКнопкиВыбора", "ChoiceButtonRepresentation", "ОтображениеКнопкиВыбора.Авто"),
    ("ОтображениеПредупрежденияПриРедактировании", "WarningOnEditRepresentation", "ОтображениеПредупрежденияПриРедактировании.Авто"), ("ПредупреждениеПриРедактировании", "WarningOnEdit", "\""), ("ОтметкаНезаполненного", "MarkIncomplete", "нет"), ("НачалоПериодаОтображения", "BeginOfRepresentationPeriod", "-"), ("КонецПериодаОтображения", "EndOfRepresentationPeriod", "-"),
    ("СформироватьПриОткрытии", "GenerateOnOpen", "нет"), ("КнопкаПоУмолчанию", "DefaultButton", "нет"), ("ТолькоВоВсехДействиях", "OnlyInAllActions", "нет"), ("ПоложениеВКоманднойПанели", "LocationInCommandBar", "ПоложениеКнопкиВКоманднойПанели.Авто"), ("ОтображениеПодсказки", "ToolTipRepresentation", "ОтображениеПодсказки.Авто"),
    ("ПоложениеКоманднойПанели", "CommandBarLocation", "ПоложениеКоманднойПанелиЭлементаФормы.Авто"), ("ПоложениеСтрокиПоиска", "SearchStringLocation", "ПоложениеСтрокиПоиска.Авто"), ("ВыравниваниеЭлементовИЗаголовков", "ChildItemsAlign", "ВариантВыравниванияЭлементовИЗаголовков.Авто"), ("Объединенная", "United", "да"),
    ("Пометка", "Check", "нет"), ("РастягиватьПоВертикали", "VerticalStretch", "-"), ("МаксимальнаяШирина", "MaxWidth", "0"), ("МаксимальнаяВысота", "MaxHeight", "0"), ("АвтоМаксимальнаяШирина", "AutoMaxWidth", "да"), ("АвтоМаксимальнаяВысота", "AutoMaxHeight", "да"), ("ЦветФонаЗаголовка", "TitleBackColor", "-"), ("ЦветТекстаПодвала", "FooterTextColor", "-"),
    ("ШрифтПодвала", "FooterFont", "-"), ("ЦветФонаПодвала", "FooterBackColor", "-"), ("ГоризонтальноеПоложение", "HorizontalAlign", "ГоризонтальноеПоложениеЭлемента.Авто"), ("ВертикальноеПоложение", "VerticalAlign", "ВертикальноеПоложениеЭлемента.Авто"), ("ГоризонтальноеПоложениеЗаголовка", "TitleHorizontalAlign", "ГоризонтальноеПоложениеЭлемента.Авто"),
    ("ГоризонтальноеПоложениеВШапке", "HeaderHorizontalAlign", "ГоризонтальноеПоложениеЭлемента.Авто"), ("ГоризонтальноеПоложениеВПодвале", "FooterHorizontalAlign", "ГоризонтальноеПоложениеЭлемента.Авто"), ("ТекстПодвала", "FooterText", "\""), ("ПутьКДаннымПодвала", "FooterDataPath", "\""), ("ПутьКДаннымЗаголовка", "TitleDataPath", "\""),
    ("ПутьКДаннымКартинкиСтроки", "RowPictureDataPath", "\""), ("ОграничениеТипа", "TypeRestriction", "-"), ("ВыбиратьТип", "ChooseType", "да"), ("АвтоВыборНезаполненного", "AutoChoiceIncomplete", "нет"), ("РежимВыбораИзСписка", "ListChoiceMode", "нет"), ("БыстрыйВыбор", "QuickChoice", "-"), ("ФиксацияВТаблице", "FixingInTable", "ФиксацияВТаблице.Нет"),
    ("ОтборСтрок", "RowFilter", "-"), ("Вывод", "Output", "ИспользованиеВывода.Авто"), ("Защита", "Protection", "нет"), ("Редактирование", "Edit", "нет"), ("ОтображатьСетку", "ShowGrid", "нет"), ("ОтображатьЗаголовки", "ShowHeaders", "нет"), ("ОтображатьГруппировки", "ShowGroups", "да"), ("ЦветФонаСтрок", "RowsBackColor", "-"),
    ("Подвал", "Footer", "нет"), ("Шапка", "Header", "да"), ("РазрешитьНачалоПеретаскивания", "EnableStartDrag", "нет"), ("РазрешитьПеретаскивание", "EnableDrag", "нет"), ("ФигураКнопки", "Shape", "ФигураКнопки.Авто"), ("ОтображениеФигуры", "ShapeRepresentation", "ОтображениеФигурыКнопки.Авто"), ("Поведение", "Behavior", "ПоведениеОбычнойГруппы.Авто"),
    ("ОтображениеУправления", "ControlRepresentation", "ОтображениеУправленияОбычнойГруппы.Авто"), ("ЗаголовокСвернутогоОтображения", "CollapsedRepresentationTitle", "\""), ("РазмерКартинки", "PictureSize", "РазмерКартинки.РеальныйРазмер"), ("ПоложениеКартинки", "PictureLocation", "ПоложениеКартинкиКнопкиФормы.Авто"), ("ВажностьПриОтображении", "DisplayImportance", "ВажностьПриОтображении.Авто"),
    ("ВыборГруппИЭлементов", "ChoiceFoldersAndItems", "ГруппыИЭлементы.Авто"), ("ИсторияВыбораПриВводе", "ChoiceHistoryOnInput", "ИсторияВыбораПриВводе.Авто"), ("ВидПереключателя", "RadioButtonType", "ВидПереключателя.Авто"), ("ВидФлажка", "CheckBoxType", "ВидФлажка.Авто"),
];
/// Whole things inside an element.
const INSIDE: [(&str, &str, &str); 4] = [("РасширеннаяПодсказка", "ExtendedTooltip", "ExtendedTooltip"), ("КонтекстноеМеню", "ContextMenu", "ContextMenu"), ("КоманднаяПанель", "CommandBar", "AutoCommandBar"), ("ОтображениеСостояния", "StateRepresentation", "")];

fn of(all: &'static [Aspect], low: &str) -> Option<&'static Aspect> { all.iter().find(|a| a.0.to_lowercase() == low || a.1.eq_ignore_ascii_case(low)) }
fn usual(a: &Aspect) -> Value {
    match a.2 { "да" => Value::Bool(true), "нет" => Value::Bool(false), "0" => Value::int(0), "\"" => Value::str(""), "-" => Value::Undefined, e => { let (k, v) = e.split_once('.').unwrap_or((e, "")); Value::Sys(k.into(), v.into()) } }
}
/// What the file of a form says, of the same kind as the usual value.
fn told(a: &Aspect, n: roxmltree::Node) -> Option<Value> {
    let c = child(n, a.1)?;
    if c.children().any(|x| x.is_element()) { return None }
    let t = c.text().unwrap_or("").trim();
    match usual(a) {
        Value::Bool(_) => Some(Value::Bool(t == "true")), Value::Num(_) => t.parse().ok().map(Value::Num), Value::Str(_) => Some(Value::str(t)),
        Value::Sys(k, _) => crate::builtins::enum_value(&k, &t.to_lowercase()).map(|v| Value::Sys(k.clone(), v.into())),
        _ => match t { "true" => Some(Value::Bool(true)), "false" => Some(Value::Bool(false)), _ => None },
    }
}
/// Everything that differs from the usual, for `Item::look`. `say`: words told in several languages.
pub(crate) fn read_item(n: roxmltree::Node, say: impl Fn(roxmltree::Node) -> String) -> Vec<(String, Value)> {
    let many = |a: &Aspect| child(n, a.1).filter(|c| a.2 == "\"" && c.children().any(|x| x.is_element())).map(|c| Value::str(&say(c)));
    OF_ITEM.iter().filter_map(|a| Some((a.0.to_lowercase(), told(a, n).or_else(|| many(a))?))).collect()
}
pub(crate) fn read_form(cfg: &crate::meta::Config, n: roxmltree::Node) -> Vec<(String, Value)> {
    let mut v: Vec<(String, Value)> = OF_FORM.iter().filter_map(|a| Some((a.0.to_lowercase(), told(a, n)?))).collect();
    if let Some(c) = child(n, "ConditionalAppearance").or_else(|| child(child(n, "Attributes")?, "ConditionalAppearance")) { v.push(("условноеоформление".into(), crate::dcs::looks_of(cfg, c))) }
    v
}
/// Names that a form module may set: they are not its variables.
pub(crate) fn names() -> impl Iterator<Item = Text> { OF_FORM.iter().flat_map(|a| [Text::from(&*a.0.to_lowercase()), Text::from(&*a.1.to_lowercase())]).chain(["команднаяпанель", "commandbar", "условноеоформление", "conditionalappearance"].map(Text::from)) }

type More = RefCell<Vec<(String, Value)>>;
fn held(m: &More, key: &str, first: impl FnOnce() -> Value) -> Value {
    if let Some(v) = m.borrow().iter().find(|x| x.0 == key) { return v.1.clone() }
    let v = first();
    m.borrow_mut().push((key.into(), v.clone()));
    v
}
fn put(m: &More, key: String, v: Value) { let mut m = m.borrow_mut(); m.retain(|x| x.0 != key); m.push((key, v)) }
impl Interp {
    pub(crate) fn form_more(&self, f: &Form, low: &str) -> Option<Value> {
        if matches!(low, "условноеоформление" | "conditionalappearance") { return Some(held(&f.more, "условноеоформление", || f.def.more.iter().find(|x| x.0 == "условноеоформление").map_or_else(|| crate::dcs::Part::new("УсловноеОформлениеКомпоновкиДанных"), |x| crate::dcs::copy(&x.1)))) }
        let a = of(&OF_FORM, low)?;
        let key = a.0.to_lowercase();
        let v = f.more.borrow().iter().find(|x| x.0 == key).map(|x| x.1.clone());
        Some(v.or_else(|| f.def.more.iter().find(|x| x.0 == key).map(|x| x.1.clone())).unwrap_or_else(|| usual(a)))
    }
    /// `РежимОткрытияОкна`: nothing else may be touched while the form is open. A start that fills a new base counts on it: a document made before the end finds nothing to stand on.
    pub fn blocks_all(&self, o: &Rc<Obj>) -> bool { matches!(self.form_more(form(o), "режимоткрытияокна"), Some(Value::Sys(_, v)) if &*v == "БлокироватьВесьИнтерфейс") }
    pub(crate) fn form_more_set(&self, f: &Form, low: &str, v: &Value) -> bool { of(&OF_FORM, low).map(|a| put(&f.more, a.0.to_lowercase(), v.clone())).is_some() }
    pub(crate) fn item_more(&self, o: &Rc<Obj>, k: usize, low: &str) -> Res<Option<Value>> {
        let f = form(o);
        if let Some(a) = of(&OF_ITEM, low) { let key = a.0.to_lowercase(); return Ok(Some(f.items.borrow()[k].look.iter().find(|x| x.0 == key).map_or_else(|| usual(a), |x| x.1.clone()))) }
        let Some(x) = INSIDE.iter().find(|x| x.0.to_lowercase() == low || x.1.eq_ignore_ascii_case(low)) else { return Ok(None) };
        let key = x.0.to_lowercase();
        if let Some(v) = f.items.borrow()[k].look.iter().find(|x| x.0 == key) { return Ok(Some(v.1.clone())) }
        let own = { let i = f.items.borrow(); match x.2 { "ContextMenu" => i[k].menu, "AutoCommandBar" => i[k].bar, "ExtendedTooltip" => i[k].hint, _ => None } };
        let v = match own {
            Some(b) => Interp::item_value(o, b),
            None if x.2.is_empty() => crate::builtins::props("ОтображениеСостояния", vec![("Видимость", Value::Bool(false)), ("Текст", Value::str("")), ("Картинка", Value::Undefined), ("ДополнительныйРежимОтображения", Value::Sys("ДополнительныйРежимОтображения".into(), "НеИспользовать".into()))])?,
            None => {
                let mut i = f.items.borrow_mut();
                // an element of its own that is not among the children of any other
                let mut n = Item::new(&format!("{}{}", i[k].name, x.0), if x.2 == "ExtendedTooltip" { crate::form::What::Text } else { crate::form::What::Bar }, k);
                n.gone = true;
                i.push(n);
                let at = i.len() - 1;
                match x.2 { "ContextMenu" => i[k].menu = Some(at), "AutoCommandBar" => i[k].bar = Some(at), "ExtendedTooltip" => i[k].hint = Some(at), _ => {} }
                Interp::item_value(o, at)
            }
        };
        f.items.borrow_mut()[k].look.push((key, v.clone()));
        Ok(Some(v))
    }
    /// The name to keep a property under. `None`: elements have no such one.
    pub(crate) fn item_more_name(low: &str) -> Option<String> { of(&OF_ITEM, low).map(|a| a.0.to_lowercase()) }
    /// `ПолучитьРеквизиты`: attributes of a form, or columns of one of them.
    pub(crate) fn form_attrs(&self, o: &Rc<Obj>, path: &str) -> Res {
        let f = form(o);
        let one = |name: &str, ty: &crate::meta::Ty, title: &str| Value::obj(Obj::NewAttr { name: name.into(), ty: Box::new(ty.clone()), path: path.into(), title: title.into() });
        let all = f.attrs.borrow();
        if path.is_empty() { return Ok(Value::obj(Obj::Array(RefCell::new(all.iter().map(|a| one(&a.name, &a.ty, &a.title)).collect())))) }
        let low = path.to_lowercase();
        let v = match all.iter().find(|a| a.low == low) {
            Some(a) if !a.cols.is_empty() => a.cols.iter().map(|c| one(&c.name, &c.ty, &c.title)).collect(),
            _ => { drop(all); match self.path_value(o, &low)? {
                Value::Obj(x) => match &*x {
                    Obj::Table(t) => t.cols.borrow().iter().map(|c| one(&c.name, &c.ty, "")).collect(),
                    Obj::Tree(t) => t.cols.borrow().iter().map(|c| one(&c.name, &c.ty, "")).collect(),
                    Obj::RecordSet(s) => { let m = self.meta(s.meta); match s.tab { Some(t) => &m.tabs[t].fields, None => &m.fields }.iter().map(|c| one(&c.name, &c.ty, &c.title)).collect() }
                    Obj::Data(d) => self.meta(d.meta).fields.iter().map(|c| one(&c.name, &c.ty, &c.title)).collect(),
                    _ => vec![],
                },
                _ => vec![],
            } }
        };
        Ok(Value::obj(Obj::Array(RefCell::new(v))))
    }
    /// `Группировка` of a list.
    pub(crate) fn list_part(l: &List, low: &str) -> Option<Value> {
        let kind = match low { "группировка" | "grouping" | "group" => "ПоляГруппировкиКомпоновкиДанных", _ => return None };
        Some(held(&l.parts, kind, || Part::new(kind)))
    }
    /// The order a module has asked for, else the one of the form.
    pub(crate) fn list_order(l: &List) -> Vec<(String, bool)> { settings_of(l).iter().filter_map(part_of).flat_map(|s| part_of(&s.at("порядок")).map(crate::dcs::order_of).unwrap_or_default()).collect() }
    /// The composer of a list; it knows the fields of the list and works with its parameters.
    pub(crate) fn list_composer_of(&self, l: &List) -> Value {
        if let Some(c) = part_of(&l.composer) {
            c.put("схема", self.list_schema(l));
            for s in settings_of(l).iter().filter_map(part_of) { s.put("параметрыданных", self.list_params(l)) }
        }
        l.composer.clone()
    }
    /// `Параметры` of a list: those of its query are there before anyone has set them.
    pub(crate) fn list_params(&self, l: &List) -> Value {
        if let Some(p) = part_of(&l.params) { for n in params_of(&l.text.borrow()) { if p.param(&n.to_lowercase()).is_none() { p.set_param(&n, Value::Undefined); if let Some(x) = p.param(&n.to_lowercase()).as_ref().and_then(part_of) { x.put("использование", Value::Bool(false)) } } } }
        crate::avail::settle(&l.params, &self.list_schema(l));
        l.params.clone()
    }
    /// Fields of a list as those of a schema: `ДоступныеПоляОтбора` and the like are found by it.
    pub(crate) fn list_schema(&self, l: &List) -> Value {
        let s = Part::new("СхемаКомпоновкиДанных");
        let mut fields = vec![];
        let mut add = |name: &str, title: &str, ty: &crate::meta::Ty| { let f = Part::new("ПолеНабораДанныхСхемыКомпоновкиДанных"); if let Some(p) = part_of(&f) { for k in ["поле", "путькданным"] { p.put(k, Value::str(name)) } p.put("заголовок", Value::str(title)); p.put("типзначения", Value::obj(Obj::Types(ty.clone()))) } fields.push(f) };
        let rows = l.rows.borrow();
        if !rows.cols.is_empty() { for c in &rows.cols { add(&c.0, "", &c.1) } }
        else if let Some(m) = l.table.get().filter(|_| l.text.borrow().trim().is_empty()) { for f in self.meta(m).fields.iter().filter(|f| f.role != crate::meta::Role::Sub) { add(&f.name, &f.title, &f.ty) } }
        else if !l.text.borrow().trim().is_empty() {
            // what the query gives, without a row read and whatever its parameters are
            let given = RefCell::new(vec![]);
            for n in params_of(&l.text.borrow()) { let _ = struct_put(&given, &n, Value::Undefined); }
            let given = Rc::new(Obj::Struct(given));
            self.db.dry.set(true);
            let r = self.query(&crate::form::plain_query(&l.text.borrow()), &given);
            self.db.dry.set(false);
            if let Some(r) = r.ok().and_then(|r| r.into_iter().next_back()) { for c in &r.cols { add(&c.0, "", &c.1) } }
        }
        // fields in braces are for the filter only
        for x in crate::list_text::offered_fields(&l.text.borrow()) { if let Some(n) = part_of(&x).map(|x| x.str("поле").to_lowercase()) { if !fields.iter().filter_map(part_of).any(|f| f.str("поле").to_lowercase() == n) { fields.push(x) } } }
        let set = Part::new("НаборДанныхЗапросСхемыКомпоновкиДанных");
        if let Some(f) = part_of(&set).map(|p| p.at("поля")) { if let Some(f) = part_of(&f) { *f.items.borrow_mut() = fields } }
        if let Some(n) = part_of(&s).map(|p| p.at("параметры")) { if let Some(n) = part_of(&n) { for x in params_of(&l.text.borrow()) { let v = Part::new("ПараметрСхемыКомпоновкиДанных"); if let Some(p) = part_of(&v) { p.put("имя", Value::str(&x)) } n.items.borrow_mut().push(v) } } }
        if let Some(n) = part_of(&s).map(|p| p.at("наборыданных")) { if let Some(n) = part_of(&n) { n.items.borrow_mut().push(set) } }
        s
    }
    /// `Новый СочетаниеКлавиш(Клавиша.Z, Ложь, Истина, Ложь)` as the window knows it: `Ctrl+Z`.
    pub(crate) fn shortcut_text(&self, v: &Value) -> Res<String> {
        let Ok(Value::Sys(_, k)) = self.get(v, "клавиша") else { return Ok(String::new()) };
        if &*k == "Нет" { return Ok(String::new()) }
        let mut t = String::new();
        for n in ["Ctrl", "Alt", "Shift"] { if matches!(self.get(v, &n.to_lowercase())?, Value::Bool(true)) { t += n; t.push('+') } }
        Ok(t + k.trim_start_matches('_'))
    }
    /// Elements of the filters of a list that work now.
    pub(crate) fn list_filters(&self, l: &List) -> Vec<Value> { settings_of(l).iter().filter_map(part_of).flat_map(|s| s.inside("отбор")).filter(|x| part_of(x).is_some_and(|x| x.used())).collect() }
    /// Fields of the main table that its filters hold to one value now.
    pub(crate) fn list_known(&self, l: &List, m: usize) -> Vec<crate::objects::Named> {
        let v = RefCell::new(vec![]);
        for x in self.list_filters(l) {
            let Some(x) = part_of(&x).filter(|x| x.str("видсравнения") == "Равно") else { continue };
            let (Value::Sys(_, n), w) = (x.at("левоезначение"), x.at("правоезначение")) else { continue };
            if !matches!(w, Value::Obj(_)) && !crate::dcs_run::empty(&w) && self.meta(m).field(&n.to_lowercase()).is_some() { let _ = struct_put(&v, &n, w); }
        }
        v.into_inner()
    }
    /// Columns a list has a filter by in its settings, whether it works now or not.
    pub(crate) fn list_filtered(&self, l: &List) -> Vec<String> {
        fn go(x: &Value, to: &mut Vec<String>) { if let Some(p) = part_of(x) { if p.kind.starts_with("Группа") { for i in p.list() { go(&i, to) } } else if let Value::Sys(_, n) = p.at("левоезначение") { to.push(n.to_lowercase()) } } }
        let mut v = vec![];
        for s in settings_of(l).iter().filter_map(part_of) { for x in s.inside("отбор") { go(&x, &mut v) } }
        v
    }
    /// An element of a filter in the query language; `of`: the type of a field, `field`: its expression.
    pub(crate) fn list_condition(&self, of: &dyn Fn(&str) -> Option<crate::meta::Ty>, x: &Value, k: &mut usize, params: &mut Vec<crate::objects::Named>, field: &dyn Fn(&str) -> String) -> Res<Option<String>> {
        let Some(x) = part_of(x).filter(|x| x.used()) else { return Ok(None) };
        if x.kind.starts_with("Группа") {
            let mut v = vec![];
            for i in x.list() { if let Some(t) = self.list_condition(of, &i, k, params, field)? { v.push(t) } }
            if v.is_empty() { return Ok(None) }
            return Ok(Some(match x.str("типгруппы").as_str() { "ГруппаИли" => format!("({})", v.join(" ИЛИ ")), "ГруппаНе" => format!("НЕ ({})", v.join(" И ")), _ => format!("({})", v.join(" И ")) }));
        }
        let (name, how) = (self.text(&x.at("левоезначение"))?, x.str("видсравнения"));
        let (expr, field) = (field, field(&name));
        Ok(Some(match how.as_str() {
            "Заполнено" | "НеЗаполнено" => {
                let mut or = vec![format!("ЕСТЬNULL({field}, НЕОПРЕДЕЛЕНО) = НЕОПРЕДЕЛЕНО")];
                // an empty text, date, number or reference is not filled either
                if let Some(t) = of(&name) {
                    // there is nothing under an empty reference
                    if !t.mixed() { or.clear(); if name.contains('.') { or.push(format!("{field} ЕСТЬ NULL")) } }
                    if t.str.is_some() { or.push(format!("{field} = \"\"")) }
                    if t.num.is_some() { or.push(format!("{field} = 0")) }
                    if t.date { or.push(format!("{field} = ДАТАВРЕМЯ(1, 1, 1)")) }
                    if t.boolean && or.is_empty() { or.push("ЛОЖЬ".into()) }
                    if t.refs.len() <= 8 || or.is_empty() { for m in t.refs { let o = self.meta(m); or.push(format!("{field} = ЗНАЧЕНИЕ({}.{}.ПустаяСсылка)", o.kind.ru(), o.name)) } }
                    if or.is_empty() { or.push(format!("ЕСТЬNULL({field}, НЕОПРЕДЕЛЕНО) = НЕОПРЕДЕЛЕНО")) }
                }
                format!("{}({})", if how == "Заполнено" { "НЕ " } else { "" }, or.join(" ИЛИ "))
            }
            h => {
                let n = format!("Отбор{k}");
                *k += 1;
                let t = crate::dcs_run::condition(h, &field, &n).ok_or_else(|| format!("Отбор списка «{h}» пока не поддерживается"))?;
                match x.at("правоезначение") { Value::Sys(s, f) if &*s == "ПолеКомпоновкиДанных" => t.replace(&format!("&{n}"), &expr(&f)), v => { params.push(crate::objects::Named { name: (&*n).into(), low: n.to_lowercase().into(), value: crate::dcs_run::operand(self, h, v)? }); t } }
            }
        }))
    }
}
type List = crate::form::List;
/// Parameters named in a query, each once.
fn params_of(text: &str) -> Vec<String> { let mut v: Vec<String> = vec![]; for t in text.split('&').skip(1) { let n: String = t.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect(); if !n.is_empty() && !v.iter().any(|x| x.to_lowercase() == n.to_lowercase()) { v.push(n) } } v }
const OF_COMMAND: [Aspect; 8] = [("Картинка", "Picture", "-"), ("Отображение", "Representation", "ОтображениеКнопки.Авто"), ("СочетаниеКлавиш", "Shortcut", "-"), ("ИзменяетСохраняемыеДанные", "ModifiesStoredData", "нет"), ("ИспользованиеТекущейСтроки", "CurrentRowUse", "-"), ("ТекущаяСтрокаИспользование", "CurrentRowUsage", "-"), ("СвязанныйЭлемент", "AssociatedTable", "-"), ("Пометка", "Check", "нет")];
/// A property of a command of a form: the name it is kept under and what it is at first.
pub(crate) fn of_command(low: &str) -> Option<(String, Value)> { of(&OF_COMMAND, low).map(|a| (a.0.to_lowercase(), usual(a))) }
/// The settings of a list and the fixed ones.
pub(crate) fn settings_of(l: &List) -> [Value; 2] { part_of(&l.composer).map_or([Value::Undefined, Value::Undefined], |c| [c.at("настройки"), c.at("фиксированныенастройки")]) }
pub(crate) fn list_composer(told: Option<&Value>) -> Value {
    let c = Part::new("КомпоновщикНастроекКомпоновкиДанных");
    if let (Some(p), Some(t)) = (part_of(&c), told) { p.put("настройки", crate::dcs::copy(t)) }
    c
}
/// `Отбор` in the parameters of a form.
pub(crate) fn list_filter(composer: &Value, field: &str, v: Value) {
    let x = Part::new("ЭлементОтбораКомпоновкиДанных");
    if let Some(p) = part_of(&x) {
        p.put("левоезначение", crate::dcs::sys("ПолеКомпоновкиДанных", field));
        if matches!(v, Value::Obj(_)) { p.put("видсравнения", crate::dcs::sys("ВидСравненияКомпоновкиДанных", "ВСписке")) }
        p.put("правоезначение", v);
    }
    if let Some(f) = part_of(composer).map(|c| c.at("настройки")).as_ref().and_then(part_of).map(|s| s.at("отбор")) { if let Some(f) = part_of(&f) { f.items.borrow_mut().push(x) } }
}
/// A person has asked for this order.
pub(crate) fn list_sort(l: &List, field: &str, down: bool) {
    list_order_set(l, &[(field.into(), down)]);
}
/// The order a person has asked for; the one before the first of these is remembered.
pub(crate) fn list_order_set(l: &List, by: &[(String, bool)]) {
    list_order_first(l);
    for (k, s) in settings_of(l).iter().filter_map(part_of).enumerate() { if let Some(o) = part_of(&s.at("порядок")) { *o.items.borrow_mut() = if k == 0 { by.iter().map(|(f, down)| crate::dcs::order_item(f, *down)).collect() } else { vec![] } } }
}
/// The order of the configuration, whatever the person has asked for.
pub(crate) fn list_order_first(l: &List) -> Vec<(String, bool)> {
    l.set.first.borrow_mut().get_or_insert_with(|| Interp::list_order(l)).clone()
}
/// `УстановитьОграниченияИспользованияВОтборе(поля)`, `…ВПорядке`, `…ВГруппировке` and those that give them back: our window offers no settings of a list, so they are only held.
pub(crate) fn list_limits(l: &List, low: &str, a: &[Value]) -> Option<Res> {
    let (put_it, key) = match (low.strip_prefix("установить").or(low.strip_prefix("set")), low.strip_prefix("получить").or(low.strip_prefix("get"))) { (Some(k), _) => (true, k), (_, Some(k)) => (false, k), _ => return None };
    let key = ["отбор", "порядк", "группировк"].iter().zip(["filter", "order", "group"]).find(|k| key.contains(k.0) || key.contains(k.1))?.0;
    let key = format!("ограничения{key}");
    let Some(v) = a.first().filter(|_| put_it) else { return Some(Ok(held(&l.parts, &key, || Value::obj(Obj::Array(Default::default()))))) };
    put(&l.parts, key, v.clone());
    Some(Ok(Value::Undefined))
}
/// The first value of an attribute whose kind the window does not draw.
pub(crate) fn made(i: &Interp, tag: &str, cols: &[crate::meta::Field]) -> Res {
    let v = i.create(match tag { "ValueTree" => "деревозначений", "SettingsComposer" => "компоновщикнастроеккомпоновкиданных", "StandardPeriod" => "стандартныйпериод", "TypeDescription" => "описаниетипов", "Chart" => "диаграмма", "GeographicalSchema" | "ГеографическаяСхема" => "географическаясхема", "GraphicalSchema" | "ГрафическаяСхема" => "графическаясхема", "FormattedDocument" => "форматированныйдокумент", "PDFDocument" => "документpdf", "UUID" => return Ok(crate::value::uuid(&[0; 16])), _ => return Ok(Value::Undefined) }, &[]);
    let Ok(v) = v else { return Ok(Value::Undefined) };
    if tag == "ValueTree" && !cols.is_empty() {
        let c = i.get(&v, "колонки")?;
        for x in cols { i.call_method(&c, "Добавить", vec![Value::str(&x.name), Value::obj(Obj::Types(x.ty.clone())), Value::str(&x.title)])?; }
    }
    Ok(v)
}
/// `Вид` of an element.
pub(crate) fn kind_of(i: &Item) -> Value {
    use crate::form::What::*;
    let (e, v) = match i.what {
        Group => ("ВидГруппыФормы", "ОбычнаяГруппа"), Pages => ("ВидГруппыФормы", "Страницы"), Page => ("ВидГруппыФормы", "Страница"), Columns => ("ВидГруппыФормы", "ГруппаКолонок"), Bar => ("ВидГруппыФормы", "КоманднаяПанель"), Popup => ("ВидГруппыФормы", "Подменю"), Buttons => ("ВидГруппыФормы", "ГруппаКнопок"),
        Button => ("ВидКнопкиФормы", if i.link { "Гиперссылка" } else { "ОбычнаяКнопка" }), Text => ("ВидДекорацииФормы", "Надпись"), Picture if !i.tag.ends_with("Field") => ("ВидДекорацииФормы", "Картинка"),
        Input => ("ВидПоляФормы", "ПолеВвода"), Label => ("ВидПоляФормы", "ПолеНадписи"), Check => ("ВидПоляФормы", "ПолеФлажка"), Radio => ("ВидПоляФормы", "ПолеПереключателя"),
        Form | Table => return Value::Undefined, _ => return crate::builtins::enum_value("ВидПоляФормы", &i.tag.to_lowercase()).map_or(Value::Undefined, |v| Value::Sys("ВидПоляФормы".into(), v.into())),
    };
    Value::Sys(e.into(), v.into())
}
