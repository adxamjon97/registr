//! Objects of the platform that only carry properties: settings of the interface, parameters of dialogs, descriptions of files. They go into a `ХранилищеЗначения` and to jobs as any other value.
//! A dialog that our window does not have says so when it is asked to appear.
/// Whether a bare name inside the module of a manager is a method of the platform's manager. Global functions with names alike, such as `СоздатьКаталог`, are not.
pub(crate) fn of_manager(low: &str) -> bool {
    ["найтипо", "findby", "срез", "slice"].iter().any(|p| low.starts_with(p)) || matches!(low, "создать" | "create" | "создатьэлемент" | "createitem" | "создатьгруппу" | "createfolder" | "создатьдокумент" | "createdocument" | "создатьузел" | "createnode" | "создатьсчет" | "createaccount" | "создатьвидрасчета" | "createcalculationtype" | "создатьзадачу" | "createtask" | "создатьбизнеспроцесс" | "createbusinessprocess" | "создатьнаборзаписей" | "createrecordset" | "создатьменеджерзаписи" | "createrecordmanager" | "создатьменеджерзначения" | "createvaluemanager" | "создатьключзаписи" | "createrecordkey" | "пустойключ" | "emptykey"
        | "пустаяссылка" | "emptyref" | "выбрать" | "select" | "выбратьиерархически" | "selecthierarchically" | "получить" | "get" | "получитьссылку" | "getref" | "получитьмакет" | "gettemplate" | "получитьформу" | "getform" | "получитьпервое" | "getfirst" | "получитьпоследнее" | "getlast" | "получитьграницу" | "getbound" | "получитьименапредопределенных" | "getpredefinednames")
}
use crate::builtins::props;
use crate::interp::{Interp, Res};
use crate::jobs::{given, need};
use crate::objects::Obj;
use crate::value::Value;

/// Both names; the properties with what is in them first: `=` a text, `0`, `+` and `-` for yes and no, `[` an array, `{` a structure, `!Перечисление.Значение`, nothing for `Неопределено`. A constructor fills them in this order.
const KINDS: &[(&str, &str)] = &[
    ("СочетаниеКлавиш|Shortcut", "Клавиша|Key!Клавиша.Нет Alt|Alt- Ctrl|Ctrl- Shift|Shift-"),
    ("Рамка|Border", "ТипРамки|BorderType Толщина|Width0"),
    ("НастройкиНачальнойСтраницы|HomePageSettings", "Состав|Content*СоставФормНачальнойСтраницы"),
    ("СоставФормНачальнойСтраницы|HomePageForms", "ЛеваяКолонка|LeftColumn[ ПраваяКолонка|RightColumn["),
    ("НастройкиИнтерфейсаКлиентскогоПриложения|ClientApplicationInterfaceSettings", "Состав|Content*НастройкиСоставаИнтерфейсаКлиентскогоПриложения"),
    ("НастройкиСоставаИнтерфейсаКлиентскогоПриложения|ClientApplicationInterfaceContentSettings", "Верх|Top[ Лево|Left[ Низ|Bottom[ Право|Right["),
    ("ГруппаНастройкиСоставаИнтерфейсаКлиентскогоПриложения|ClientApplicationInterfaceContentSettingsGroup", "Элементы|Items["),
    ("ЭлементНастройкиСоставаИнтерфейсаКлиентскогоПриложения|ClientApplicationInterfaceContentSettingsItem", "Имя|Name= УникальныйИдентификатор|UUID"),
    ("НастройкиКлиентскогоПриложения|ClientSettings", "ОтображатьПанелиНавигацииИДействий|ShowNavigationAndActionsPanels+ РежимОткрытияФормПриложения|ClientApplicationFormsOpenningMode!РежимОткрытияФормПриложения.Закладки ВариантМасштабаФормКлиентскогоПриложения|ClientApplicationFormScaleVariant!ВариантМасштабаФормКлиентскогоПриложения.Авто ОтображатьПанельРазделов|ShowSectionsPanel+ ВариантИнтерфейсаКлиентскогоПриложения|ClientApplicationInterfaceVariant!ВариантИнтерфейсаКлиентскогоПриложения.Такси"),
    ("ОбщиеНастройкиОбработкиОшибок|ErrorProcessingCommonSettings", "ВариантОтображенияСообщенияОбОшибке|ErrorMessageDisplayVariant!ВариантОтображенияСообщенияОбОшибке.Авто ТекстыСообщенияОбОшибке|ErrorMessageTexts{ АдресСервисаОбработкиОшибок|ErrorProcessingServiceURL= ДополнительнаяИнформацияОтчета|AdditionalReportInformation= ОтправлятьОтчет|SendReport!РежимОтправкиИнформацииОбОшибке.НеОтправлять ВключатьСведенияОбОшибкеВОтчет|IncludeDetailErrorDescriptionInReport!РежимОтправкиИнформацииОбОшибке.НеОтправлять ВключатьИнформациюИнформационнойБазыВОтчет|IncludeInfobaseInformationInReport!РежимОтправкиИнформацииОбОшибке.НеОтправлять"),
    ("НастройкиКомандногоИнтерфейса|CommandInterfaceSettings", "ОтображениеПанелиРазделов|SectionsPanelRepresentation!ОтображениеПанелиРазделов.КартинкаИТекст"),
    ("ОписаниеЗащитыОтОпасныхДействий|UnsafeOperationProtectionDescription", "ПредупреждатьОбОпасныхДействиях|UnsafeOperationWarnings+"),
    ("НастройкиБлокировкиАутентификации|AuthenticationLockSettings", "ДлительностьБлокировки|LockDuration0 МаксимальноеКоличествоНеуспешныхПопыток|MaxUnsuccessfulAttemptsCount0"),
    ("ОтчетОбОшибке|ErrorReport", "ИнформацияОбОшибке|ErrorInfo ОписаниеОшибкиПользователем|UserDescription= ВключаемыеФайлы|IncludedFiles["),
    ("ОписаниеПередаваемогоФайла|TransferableFileDescription", "Имя|Name= Хранение|Location="),
    ("ПараметрыДиалогаПолученияФайлов|GetFilesDialogParameters", "Заголовок|Title= ВыборКаталога|ChooseDirectory+"),
    ("ПараметрыДиалогаПомещенияФайлов|PutFilesDialogParameters", "Заголовок|Title= МножественныйВыбор|MultipleChoice- Фильтр|Filter="),
    ("ПараметрыЧтенияXML|XMLReaderSettings", "Версия|Version=1.0 Контекст|Context= РазрешениеОпределений|ValidationType ПропускатьПробельные|IgnoreWhitespace+"),
    ("ДиалогВыбораФайла|FileDialog", "Режим|Mode!РежимДиалогаВыбораФайла.Открытие Заголовок|Title= ПолноеИмяФайла|FullFileName= Каталог|Directory= Фильтр|Filter= ИндексФильтра|FilterIndex0 Расширение|DefaultExt= МножественныйВыбор|Multiselect- ВыбранныеФайлы|SelectedFiles[ ПредварительныйПросмотр|Preview- ПроверятьСуществованиеФайла|CheckFileExist-"),
    ("ДиалогРасписанияРегламентногоЗадания|ScheduledJobDialog", "Расписание|Schedule"), ("ДиалогРедактированияСтандартногоПериода|StandardPeriodEditDialog", "Период|Period"), ("ДиалогВыбораЦвета|ColorChooseDialog", "Цвет|Color"), ("ДиалогВыбораШрифта|FontChooseDialog", "Шрифт|Font"),
    ("ТекстыСообщенияОбОшибке|ErrorMessageDisplayVariant", "Текст|Text= Заголовок|Title="), ("ВыборНастроек|SettingsChoice", ""), ("ПараметрВыбора|ChoiceParameter", "Имя|Name= Значение|Value"), ("СвязьПараметраВыбора|ChoiceParameterLink", "Имя|Name= ПутьКДанным|DataPath= ИзменениеЗначения|ValueChange!РежимИзмененияСвязанногоЗначения.Очищать"), ("СвязьПоТипу|TypeLink", "ПутьКДанным|DataPath= ЭлементСвязи|LinkItem0"), ("ОписаниеИсточникаДанных|DataSourceDescription", "ИмяИсточникаДанных|DataSourceName="),
];
struct Kind { ru: &'static str, props: Vec<(&'static str, &'static str, &'static str)> }
fn kind(low: &str) -> Option<Kind> {
    static ALL: crate::fast::Names<&'static (&'static str, &'static str)> = std::sync::OnceLock::new();
    let k = crate::fast::by_name(&ALL, KINDS.iter().map(|k| (k.0, k)), low)?;
    let props = k.1.split_whitespace().map(|p| {
        let (ru, rest) = p.split_once('|').unwrap_or((p, ""));
        let at = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
        (ru, &rest[..at], &rest[at..])
    }).collect();
    Some(Kind { ru: k.0.split('|').next()?, props })
}
/// The Russian name of an English property of one of these.
pub(crate) fn prop_ru(low: &str) -> Option<String> {
    if !low.is_ascii() { return None }
    KINDS.iter().flat_map(|k| k.1.split_whitespace()).filter_map(|p| p.split_once('|')).find(|(_, e)| e[..e.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(e.len())].eq_ignore_ascii_case(low)).map(|p| p.0.to_lowercase())
}
/// The kind of an object that was kept.
pub(crate) fn known(name: &str) -> Option<&'static str> { if name == "БлокировкаСеансов" { return Some("БлокировкаСеансов") } kind(&name.to_lowercase()).map(|k| k.ru) }
pub(crate) fn new(low: &str, a: &[Value]) -> Res<Option<Value>> {
    let Some(k) = kind(low) else { return Ok(None) };
    let mut v = vec![];
    for (i, (ru, _, d)) in k.props.iter().enumerate() {
        v.push((*ru, match (given(a, i), d.chars().next()) {
            (Some(x), _) => x.clone(), (_, Some('=')) => Value::str(&d[1..]), (_, Some('0')) => Value::int(0), (_, Some('+')) => Value::Bool(true), (_, Some('-')) => Value::Bool(false),
            (_, Some('[')) => Value::obj(Obj::Array(Default::default())), (_, Some('{')) => Value::obj(Obj::Struct(Default::default())), (_, Some('*')) => new(&d[1..].to_lowercase(), &[])?.unwrap_or(Value::Undefined),
            (_, Some('!')) => { let (e, x) = d[1..].split_once('.').unwrap_or((&d[1..], "")); Value::Sys(e.into(), x.into()) } _ => Value::Undefined,
        }));
    }
    props(k.ru, v).map(Some)
}
impl Interp {
    /// Methods of those that have any.
    pub(crate) fn plain_call(&self, kind: &str, o: &std::rc::Rc<Obj>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let me = Value::Obj(o.clone());
        Ok(Some(match (kind, low) {
            ("НастройкиНачальнойСтраницы", "получитьсоставформ" | "getforms") | ("НастройкиИнтерфейсаКлиентскогоПриложения", "получитьсостав" | "getcontent") => self.get(&me, "состав")?,
            ("НастройкиНачальнойСтраницы", "установитьсоставформ" | "setforms") | ("НастройкиИнтерфейсаКлиентскогоПриложения", "установитьсостав" | "setcontent") => { self.set(&me, "состав", need(a, 0)?.clone())?; Value::Undefined }
            ("ГруппаНастройкиСоставаИнтерфейсаКлиентскогоПриложения", "добавить" | "add") => return self.call_method(&self.get(&me, "элементы")?, "Добавить", a.to_vec()).map(Some),
            ("ОтчетОбОшибке", "записать" | "write") => {
                let Some(p) = crate::jobs::given(a, 0) else { return Err("ОтчетОбОшибке: нужно имя файла, окно выбора пока не поддерживается".into()) };
                let t = self.error_text("подробноепредставлениеошибки", &[self.get(&me, "информацияобошибке")?]).unwrap_or_else(|| Ok(Value::str("")))?;
                let p = self.text(p)?;
                crate::allow::write(&p)?;
                std::fs::write(&p, format!("{}\n{}\n", self.text(&t)?, self.text(&self.get(&me, "описаниеошибкипользователем")?)?)).map_err(|x| format!("{p}: {x}"))?;
                Value::Undefined
            }
            // the settings say «не отправлять»: there is no service to send it to
            ("ОтчетОбОшибке", "отправить" | "send") => Value::Undefined,
            ("ДиалогВыбораФайла", "показать" | "show") => { self.asks.borrow_mut().push(crate::form::Ask::Files(self.files_of(&me)?, crate::later::told(self, need(a, 0)?.clone(), &me))); Value::Undefined }
            ("ДиалогВыбораФайла", "выбратьасинх" | "chooseasync") => { let p = crate::wait::Promise::open(); self.asks.borrow_mut().push(crate::form::Ask::Files(self.files_of(&me)?, crate::later::told(self, p.clone(), &me))); p }
            ("ДиалогВыбораФайла", "выбрать" | "choose") if self.picks.get().is_some() => { let f = self.files_of(&me)?; let r = self.picks.get().map_or(vec![], |p| p(f)); if !r.is_empty() { crate::later::picked(self, &me, &crate::later::paths_value(r.iter().cloned()))? } Value::Bool(!r.is_empty()) }
            (_, "показать" | "show" | "выбрать" | "choose" | "выбратьасинх") if kind.starts_with("Диалог") => return Err(format!("{kind}: окно пока не поддерживается").into()),
            _ => return Ok(None),
        }))
    }
}
/// `ГенераторСлучайныхПаролей.СлучайныйПароль`: letters of both cases, digits and signs, without those that look alike.
pub(crate) fn password(least: usize) -> String {
    const SETS: [&[u8]; 4] = [b"abcdefghijkmnpqrstuvwxyz", b"ABCDEFGHJKLMNPQRSTUVWXYZ", b"23456789", b"!#$%&*+-=?@_"];
    let n = least.clamp(8, 1000);
    let mut pool: Vec<u8> = vec![];
    // a number below `m`, each as likely as any other; ids have fixed bits, so they go through a hash
    let mut fill = |m: usize| loop {
        let Some(b) = pool.pop() else { use sha2::Digest; let mut h = sha2::Sha256::new(); for _ in 0..4 { h.update(crate::db::new_id()) } pool.extend(h.finalize()); continue };
        if (b as usize) < 256 / m * m { return b as usize % m }
    };
    let mut out: Vec<u8> = (0..n).map(|i| { let s = SETS[if i < 4 { i } else { fill(4) }]; s[fill(s.len())] }).collect();
    for i in (1..n.min(250)).rev() { let k = fill(i + 1); out.swap(i, k) }
    String::from_utf8(out).unwrap_or_default()
}
#[test]
fn a_password_has_all_sorts_of_signs() {
    for n in [1, 8, 12, 300] {
        let p = password(n);
        assert_eq!(p.len(), n.max(8));
        assert!(p.chars().any(|c| c.is_ascii_lowercase()) && p.chars().any(|c| c.is_ascii_uppercase()) && p.chars().any(|c| c.is_ascii_digit()) && p.chars().any(|c| !c.is_ascii_alphanumeric()));
    }
    assert_ne!(password(12), password(12));
}
