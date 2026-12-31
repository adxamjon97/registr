//! Things of the platform that live in files of their own: a tree of XML, objects of a schema, a schema of a query. Each says itself what it answers; the interpreter knows only this trait.
use crate::interp::{Interp, Res};
use crate::objects::Obj;
use crate::value::Value;
use crate::wire::Thing;
use std::any::Any;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

/// `None` everywhere: there is no such property or method.
pub trait Extra: Any {
    fn kind(&self) -> &'static str;
    fn get(&self, _i: &Interp, _me: &Rc<Obj>, _low: &str) -> Res<Option<Value>> { Ok(None) }
    /// `false`: there is no such property.
    fn set(&self, _i: &Interp, _me: &Rc<Obj>, _low: &str, _v: &Value) -> Res<bool> { Ok(false) }
    /// A parameter that is given back is changed in `a`.
    fn call(&self, _i: &Interp, _me: &Rc<Obj>, _low: &str, _a: &mut [Value]) -> Res<Option<Value>> { Ok(None) }
    fn nth(&self, _i: &Interp, _n: usize) -> Res<Option<Value>> { Err("Итератор для значения не определен".into()) }
    /// The text of it, when it is not the name of its type.
    fn text(&self, _i: &Interp) -> Res<Option<String>> { Ok(None) }
    fn any(&self) -> &dyn Any;
}
pub(crate) fn made(x: impl Extra) -> Rc<Obj> { Rc::new(crate::wire::obj(Thing::Extra(Box::new(x)))) }
pub(crate) fn value(x: impl Extra) -> Value { Value::Obj(made(x)) }
pub(crate) fn of_obj<T: 'static>(o: &Obj) -> Option<&T> { match o { Obj::Wire(t) => match &**t { Thing::Extra(x) => x.any().downcast_ref(), _ => None }, _ => None } }
pub(crate) fn of<T: 'static>(v: &Value) -> Option<&T> { match v { Value::Obj(o) => of_obj(o), _ => None } }
/// A filter in words, as people read it: `Пометка удаления Равно "Нет" И Код Больше "5"`.
fn filter_text(i: &Interp, f: &crate::dcs::Part) -> Res<String> {
    let side = |v: Value| match crate::dcs_run::path_of(&v) { Some(p) => Ok(p.split('.').map(crate::ui::label).collect::<Vec<_>>().join(".")), None => i.text(&v).map(|t| format!("\"{t}\"")) };
    let mut out = vec![];
    for p in f.list().iter().filter_map(crate::dcs::part_of).filter(|p| p.used()) {
        let own = p.str("представление");
        let how = p.str("видсравнения");
        out.push(if !own.is_empty() { own } else if p.kind != "ЭлементОтбораКомпоновкиДанных" {
            let t = filter_text(i, p)?;
            if t.is_empty() { continue }
            format!("{}({t})", if p.str("типгруппы") == "ГруппаНе" { t!("НЕ ") } else { "" })
        } else { format!("{} {}{}", side(p.at("левоезначение"))?, crate::ui::label(&how), if how.ends_with("аполнено") { String::new() } else { format!(" {}", side(p.at("правоезначение"))?) }) });
    }
    Ok(out.join(if f.str("типгруппы") == "ГруппаИли" { t!(" ИЛИ ") } else { t!(" И ") }))
}
/// The text of a value that is not a reference.
pub(crate) fn text_of(i: &Interp, v: &Value) -> Res<String> {
    if let Value::Obj(o) = v { if let Obj::Wire(t) = &**o { if let Thing::Extra(x) = &**t { if let Some(t) = x.text(i)? { return Ok(t) } } } }
    if let Value::Obj(o) = v { if let Obj::Part(p) = &**o { if p.kind == "ОтборКомпоновкиДанных" { return filter_text(i, p) } } }
    // an element of `СписокЗначений` is named as people see it
    if let Value::Obj(o) = v { if let Obj::Row(c, v) = &**o { if crate::objects::of_choice(c) { let v = v.borrow(); let said = v[1].text(); return if said.is_empty() { i.text(&v[0]) } else { Ok(said) } } } }
    Ok(v.text())
}
/// Lists of the platform that a module only reads: `Количество`, `Получить`, `[i]`, `Для Каждого`.
pub(crate) struct List(pub &'static str, pub Vec<Value>);
impl Extra for List {
    fn kind(&self) -> &'static str { self.0 }
    fn any(&self) -> &dyn Any { self }
    fn call(&self, i: &Interp, _: &Rc<Obj>, low: &str, a: &mut [Value]) -> Res<Option<Value>> { of_list(i, self, self.1.len(), low, a) }
    fn nth(&self, _: &Interp, n: usize) -> Res<Option<Value>> { Ok(self.1.get(n).cloned()) }
}
/// The methods every such list has.
pub(crate) fn of_list(i: &Interp, l: &dyn Extra, size: usize, low: &str, a: &[Value]) -> Res<Option<Value>> {
    Ok(Some(match low {
        "количество" | "count" => Value::int(size as i64),
        "получить" | "get" | "элемент" | "item" => return l.nth(i, crate::interp::idx(crate::jobs::need(a, 0)?)?)?.map(Some).ok_or_else(|| "Индекс находится за границами массива".into()),
        "индекс" | "indexof" => { let v = crate::jobs::need(a, 0)?; let mut n = 0; while let Some(x) = l.nth(i, n)? { if x.eq(v) { return Ok(Some(Value::int(n as i64))) } n += 1 } Value::int(-1) }
        _ => return Ok(None),
    }))
}
type New = fn(&Interp, &str, &[Value]) -> Res<Option<Value>>;
/// Constructors, by either name in lower case.
pub(crate) fn new(i: &Interp, low: &str, a: &[Value]) -> Res<Option<Value>> {
    const ALL: &[New] = &[crate::dom::new, crate::xdto::new, crate::xslt::new, crate::qschema::new, crate::builder::new, crate::rich::new, crate::jwt::new, crate::oauth::new, crate::queue::new, crate::proto::new, crate::connect::new, crate::form_steps::new, crate::gantt::new, crate::pdf_doc::new];
    for f in ALL { if let Some(v) = f(i, low, a)? { return Ok(Some(v)) } }
    Ok(None)
}
/// Names of types in both languages, as people see them.
const TYPES: &[(&str, &str)] = &[
    ("PDFDocument", "ДокументPDF"), ("PDFPage", "СтраницаPDF"), ("PDFPageCollection", "КоллекцияСтраницPDF"),
    ("ProtobufPackage", "ПакетProtobuf"), ("ConnectClient", "КлиентConnect"), ("ConnectCall", "ВызовConnect"),
    ("TestedApplication", "ТестируемоеПриложение"), ("TestedClientApplicationWindow", "ТестируемоеОкноКлиентскогоПриложения"), ("TestedForm", "ТестируемаяФорма"), ("TestedFormField", "ТестируемоеПолеФормы"), ("TestedFormButton", "ТестируемаяКнопкаФормы"), ("TestedFormTable", "ТестируемаяТаблицаФормы"), ("TestedFormGroup", "ТестируемаяГруппаФормы"), ("TestedFormDecoration", "ТестируемаяДекорацияФормы"),
    ("GanttChart", "ДиаграммаГанта"), ("GanttChartPoint", "ТочкаДиаграммыГанта"), ("GanttChartSeries", "СерияДиаграммыГанта"), ("GanttChartValue", "ЗначениеДиаграммыГанта"), ("GanttChartValueInterval", "ИнтервалЗначенияДиаграммыГанта"), ("TimeScale", "ШкалаВремени"), ("TimeScaleItem", "ЭлементШкалыВремени"),
    ("DOMDocument", "ДокументDOM"), ("DOMElement", "ЭлементDOM"), ("DOMAttribute", "АтрибутDOM"), ("DOMText", "ТекстDOM"), ("DOMComment", "КомментарийDOM"), ("DOMCDATASection", "СекцияCDATADOM"), ("DOMProcessingInstruction", "ИнструкцияОбработкиDOM"),
    ("DOMDocumentFragment", "ФрагментДокументаDOM"), ("DOMBuilder", "ПостроительDOM"), ("DOMWriter", "ЗаписьDOM"), ("DOMNamespaceResolver", "РазыменовательПространствИменDOM"), ("DOMNodeList", "СписокУзловDOM"), ("DOMNamedNodeMap", "КоллекцияИменованныхУзловDOM"), ("XPathResult", "РезультатXPath"),
    ("HTMLDocument", "ДокументHTML"), ("HTMLElement", "ЭлементHTML"), ("HTMLReader", "ЧтениеHTML"), ("HTMLWriter", "ЗаписьHTML"), ("HTMLBodyElement", "ЭлементТелоHTML"), ("HTMLDivElement", "ЭлементБлокHTML"), ("HTMLTableElement", "ЭлементТаблицаHTML"), ("HTMLImageElement", "ЭлементКартинкаHTML"),
    ("", "ЭлементФорматированногоТекстаHTML"), ("", "ЭлементЯкорьHTML"), ("", "ЭлементПараграфHTML"), ("", "ЭлементШрифтHTML"), ("", "ЭлементСтрокаТаблицыHTML"), ("", "ЭлементЯчейкаТаблицыHTML"), ("", "ЭлементПереводСтрокиHTML"), ("", "КоллекцияHTML"),
    ("XDTOFactory", "ФабрикаXDTO"), ("XDTODataObject", "ОбъектXDTO"), ("XDTOList", "СписокXDTO"), ("XDTODataValue", "ЗначениеXDTO"), ("XDTOObjectType", "ТипОбъектаXDTO"), ("XDTOValueType", "ТипЗначенияXDTO"), ("XDTOSerializer", "СериализаторXDTO"), ("XDTOPackage", "ПакетXDTO"),
    ("ReportBuilder", "ПостроительОтчета"), ("QueryBuilder", "ПостроительЗапроса"), ("DataSourceDescription", "ОписаниеИсточникаДанных"), ("ReportBuilderSettings", "НастройкиПостроителяОтчета"),
    ("QuerySchema", "СхемаЗапроса"), ("QuerySchemaSelectQuery", "ЗапросВыбораСхемыЗапроса"), ("QuerySchemaTableDropQuery", "ЗапросУничтоженияТаблицыСхемыЗапроса"), ("QuerySchemaTable", "ТаблицаСхемыЗапроса"), ("QuerySchemaNestedQuery", "ВложенныйЗапросСхемыЗапроса"), ("QuerySchemaTempTableDescription", "ОписаниеВременнойТаблицыСхемыЗапроса"), ("QuerySchemaExpression", "ВыражениеСхемыЗапроса"), ("QuerySchemaSource", "ИсточникСхемыЗапроса"), ("QuerySchemaColumn", "КолонкаСхемыЗапроса"), ("QuerySchemaSelectOperator", "ОператорВыбратьСхемыЗапроса"), ("FormattedDocument", "ФорматированныйДокумент"), ("Promise", "Обещание"), ("AccessToken", "ТокенДоступа"), ("OAuthClient", "КлиентOAuth"), ("XSLTransform", "ПреобразованиеXSL"), ("XMLExpandedName", "РасширенноеИмяXML"),
];
/// The name of a type by either of its names in lower case: in lower case and as people see it.
fn types() -> &'static HashMap<String, (String, &'static str)> {
    static ALL: OnceLock<HashMap<String, (String, &'static str)>> = OnceLock::new();
    ALL.get_or_init(|| TYPES.iter().flat_map(|(e, r)| [(e.to_lowercase(), (r.to_lowercase(), *r)), (r.to_lowercase(), (r.to_lowercase(), *r))]).filter(|x| !x.0.is_empty()).collect())
}
pub(crate) fn type_ru(low: &str) -> Option<&'static str> { types().get(low).map(|t| &*t.0) }
pub(crate) fn type_shown(low: &str) -> Option<&'static str> {
    // whatever `Новый` makes stands in the reference with its capitals
    static MADE: OnceLock<HashMap<String, &'static str>> = OnceLock::new();
    let made = || MADE.get_or_init(|| crate::docs::refs::entries().filter(|e| e.1.what == crate::docs::refs::What::Object).map(|e| (e.1.ru.to_lowercase(), e.1.ru)).collect()).get(low).copied();
    types().get(low).map(|t| t.1).or_else(made)
}
