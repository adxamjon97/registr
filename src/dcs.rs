//! Data composition (`СКД`): schemas, settings and the objects modules work with. Everything is a tree of `Part`s, `dcs_run.rs` makes a report of it.
use crate::interp::{idx, truth, Interp, Res};
use crate::lexer::Sym;
use crate::meta::{child, txt, Config, N};
use crate::objects::{Named, Obj};
use crate::value::{self, Value, DAY};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

/// An object of data composition: its properties, and its elements if it is a collection.
pub struct Part { pub kind: &'static str, pub props: RefCell<Vec<Named>>, pub items: RefCell<Vec<Value>>, /** The schema that settings are for: `avail.rs`. */ pub home: RefCell<Value>, /** What it was last taken from: `Родитель`. */ pub up: RefCell<std::rc::Weak<Obj>> }

/// Kinds: `Русское|English`, properties, the kind of an element that `Добавить()` makes.
/// First values: `+` true, `-` false, `=` an empty text, `@Вид` an object of this kind, `!Перечисление.Значение`, nothing: Неопределено.
const KINDS: &[(&str, &str, &str)] = &[
    ("СхемаКомпоновкиДанных|DataCompositionSchema", "ИсточникиДанных|DataSources@ИсточникиДанныхСхемыКомпоновкиДанных НаборыДанных|DataSets@НаборыДанныхСхемыКомпоновкиДанных СвязиНаборовДанных|DataSetLinks@СвязиНаборовДанныхСхемыКомпоновкиДанных ВычисляемыеПоля|CalculatedFields@ВычисляемыеПоляСхемыКомпоновкиДанных ПоляИтога|TotalFields@ПоляИтогаСхемыКомпоновкиДанных Параметры|Parameters@ПараметрыСхемыКомпоновкиДанных Макеты|Templates@МакетыСхемыКомпоновкиДанных МакетыПолей|FieldTemplates@МакетыПолейСхемыКомпоновкиДанных МакетыГруппировок|GroupTemplates@МакетыГруппировокСхемыКомпоновкиДанных МакетыЗаголовковГруппировок|GroupHeaderTemplates@МакетыЗаголовковГруппировокСхемыКомпоновкиДанных МакетыПолейИтога|TotalFieldsTemplates@МакетыПолейИтогаСхемыКомпоновкиДанных ВариантыНастроек|SettingVariants@ВариантыНастроекКомпоновкиДанных НастройкиПоУмолчанию|DefaultSettings@НастройкиКомпоновкиДанных", ""),
    ("ИсточникиДанныхСхемыКомпоновкиДанных|DataCompositionSchemaDataSources", "", "ИсточникДанныхСхемыКомпоновкиДанных"), ("ИсточникДанныхСхемыКомпоновкиДанных|DataCompositionSchemaDataSource", "Имя|Name= ТипИсточникаДанных|DataSourceType= СтрокаСоединения|ConnectionString=", ""),
    ("НаборыДанныхСхемыКомпоновкиДанных|DataCompositionSchemaDataSets", "", "НаборДанныхЗапросСхемыКомпоновкиДанных"),
    ("НаборДанныхЗапросСхемыКомпоновкиДанных|DataCompositionSchemaDataSetQuery", "Имя|Name= Запрос|Query= ИсточникДанных|DataSource= АвтоЗаполнениеДоступныхПолей|AutoFillAvailableFields+ Поля|Fields@ПоляНабораДанныхСхемыКомпоновкиДанных", ""),
    ("НаборДанныхОбъектСхемыКомпоновкиДанных|DataCompositionSchemaDataSetObject", "Имя|Name= ИмяОбъекта|ObjectName= ИсточникДанных|DataSource= Поля|Fields@ПоляНабораДанныхСхемыКомпоновкиДанных", ""),
    ("НаборДанныхОбъединениеСхемыКомпоновкиДанных|DataCompositionSchemaDataSetUnion", "Имя|Name= Элементы|Items@НаборыДанныхСхемыКомпоновкиДанных Поля|Fields@ПоляНабораДанныхСхемыКомпоновкиДанных", ""),
    ("ПоляНабораДанныхСхемыКомпоновкиДанных|DataCompositionSchemaDataSetFields", "", "ПолеНабораДанныхСхемыКомпоновкиДанных"),
    ("ПолеНабораДанныхСхемыКомпоновкиДанных|DataCompositionSchemaDataSetField", "Поле|Field= ПутьКДанным|DataPath= Заголовок|Title= Оформление|Appearance@ОформлениеКомпоновкиДанных ВыражениеПредставления|PresentationExpression= ВыраженияУпорядочивания|OrderExpressions= Роль|Role@РольПоляНабораДанныхСхемыКомпоновкиДанных ТипЗначения|ValueType ОграничениеИспользования|UseRestriction@ОграничениеИспользованияПоляСхемыКомпоновкиДанных ОграничениеИспользованияРеквизитов|AttributeUseRestriction@ОграничениеИспользованияПоляСхемыКомпоновкиДанных ДоступныеЗначения|\0choices", ""),
    // what a field may not be used for; the settings still take it, nothing is hidden by it yet
    ("ОграничениеИспользованияПоляСхемыКомпоновкиДанных|DataCompositionSchemaFieldUseRestriction", "Поле|Field- Условие|Condition- Группировка|Group- Порядок|Order-", ""),
    ("СвязиНаборовДанныхСхемыКомпоновкиДанных|DataCompositionSchemaDataSetLinks", "", "СвязьНаборовДанныхСхемыКомпоновкиДанных"),
    ("СвязьНаборовДанныхСхемыКомпоновкиДанных|DataCompositionSchemaDataSetLink", "НаборДанныхИсточник|SourceDataSet= НаборДанныхПриемник|DestinationDataSet= ВыражениеИсточник|SourceExpression= ВыражениеПриемник|DestinationExpression= Параметр|Parameter= СписокПараметров|ParameterList- Обязательная|Required+", ""),
    ("ВычисляемыеПоляСхемыКомпоновкиДанных|DataCompositionSchemaCalculatedFields", "", "ВычисляемоеПолеСхемыКомпоновкиДанных"),
    ("РольПоляНабораДанныхСхемыКомпоновкиДанных|DataCompositionSchemaDataSetFieldRole", "Измерение|Dimension- РеквизитИзмерения|DimensionAttribute- РодительскоеИзмерение|ParentDimension= НомерПериода|PeriodNumber# ТипПериода|PeriodType Остаток|Balance- ГруппаОстатка|BalanceGroup= ТипОстатка|BalanceType ТипБухгалтерскогоОстатка|AccountingBalanceType ВыражениеВидаСчета|AccountTypeExpression= ПолеСчета|AccountField= Счет|Account- ИгнорироватьЗначенияNULL|IgnoreNullValues- Обязательное|Required-", ""),
    ("ВычисляемоеПолеСхемыКомпоновкиДанных|DataCompositionSchemaCalculatedField", "ПутьКДанным|DataPath= Выражение|Expression= Заголовок|Title= Оформление|Appearance@ОформлениеКомпоновкиДанных ВыражениеПредставления|PresentationExpression= ТипЗначения|ValueType ОграничениеИспользования|UseRestriction@ОграничениеИспользованияПоляСхемыКомпоновкиДанных ДоступныеЗначения|\0choices", ""),
    // areas drawn by hand: only for a module that looks whether there are any
    ("МакетыСхемыКомпоновкиДанных|DataCompositionSchemaTemplates", "", "МакетСхемыКомпоновкиДанных"), ("МакетыПолейСхемыКомпоновкиДанных|DataCompositionSchemaFieldTemplates", "", "МакетСхемыКомпоновкиДанных"), ("МакетыГруппировокСхемыКомпоновкиДанных|DataCompositionSchemaGroupTemplates", "", "МакетСхемыКомпоновкиДанных"),
    ("МакетыЗаголовковГруппировокСхемыКомпоновкиДанных|DataCompositionSchemaGroupHeaderTemplates", "", "МакетСхемыКомпоновкиДанных"), ("МакетыПолейИтогаСхемыКомпоновкиДанных|DataCompositionSchemaTotalFieldsTemplates", "", "МакетСхемыКомпоновкиДанных"),
    ("МакетСхемыКомпоновкиДанных|DataCompositionSchemaTemplate", "Имя|Name= Поле|Field= ИмяГруппировки|GroupName= ТипМакета|TemplateType Макет|Template", ""),
    ("ПоляИтогаСхемыКомпоновкиДанных|DataCompositionSchemaTotalFields", "", "ПолеИтогаСхемыКомпоновкиДанных"),
    ("ПолеИтогаСхемыКомпоновкиДанных|DataCompositionSchemaTotalField", "ПутьКДанным|DataPath= Выражение|Expression= Группировки|Groups[", ""),
    ("ПараметрыСхемыКомпоновкиДанных|DataCompositionSchemaParameters", "", "ПараметрСхемыКомпоновкиДанных"),
    ("ПараметрСхемыКомпоновкиДанных|DataCompositionSchemaParameter", "Имя|Name= Заголовок|Title= Значение|Value Выражение|Expression= ОграничениеИспользования|UseRestriction- ДоступенСписокЗначений|ValueListAllowed- Использование|Use!ИспользованиеПараметраКомпоновкиДанных.Авто ЗапрещатьНезаполненныеЗначения|DenyIncompleteValues- ВключатьВДоступныеПоля|IncludeInAvailableFields+ ТипЗначения|ValueType ДоступныеЗначения|AvailableValues", ""),
    ("ВариантыНастроекКомпоновкиДанных|DataCompositionSettingVariants", "", "ВариантНастроекКомпоновкиДанных"),
    ("ВариантНастроекКомпоновкиДанных|DataCompositionSettingVariant", "Имя|Name= Представление|Presentation= Настройки|Settings@НастройкиКомпоновкиДанных", ""),
    ("НастройкиКомпоновкиДанных|DataCompositionSettings", "Выбор|Selection@ВыбранныеПоляКомпоновкиДанных Отбор|Filter@ОтборКомпоновкиДанных Порядок|Order@ПорядокКомпоновкиДанных УсловноеОформление|ConditionalAppearance@УсловноеОформлениеКомпоновкиДанных ПараметрыДанных|DataParameters@ЗначенияПараметровДанныхКомпоновкиДанных ПараметрыВывода|OutputParameters@ЗначенияПараметровВыводаКомпоновкиДанных Структура|Structure@КоллекцияЭлементовСтруктурыНастроекКомпоновкиДанных ДополнительныеСвойства|AdditionalProperties{} ПользовательскиеПоля|UserFields@ПользовательскиеПоляКомпоновкиДанных", ""),
    ("ПользовательскиеПоляКомпоновкиДанных|DataCompositionUserFields", "", "ПользовательскоеПолеВыражениеКомпоновкиДанных"),
    ("ПользовательскоеПолеВыражениеКомпоновкиДанных|DataCompositionUserFieldExpression", "ПутьКДанным|DataPath= Заголовок|Title= Использование|Use+ ВыражениеДетальныхЗаписей|DetailExpression= ВыражениеИтоговыхЗаписей|TotalExpression= ПредставлениеВыраженияДетальныхЗаписей|DetailExpressionPresentation= ПредставлениеВыраженияИтоговыхЗаписей|TotalExpressionPresentation=", ""),
    ("ПользовательскоеПолеВыборКомпоновкиДанных|DataCompositionUserFieldCase", "ПутьКДанным|DataPath= Заголовок|Title= Использование|Use+ Варианты|Variants@ВариантыПользовательскогоПоляВыборКомпоновкиДанных", ""),
    ("ВариантыПользовательскогоПоляВыборКомпоновкиДанных|DataCompositionUserFieldCaseVariants", "", "ВариантПользовательскогоПоляВыборКомпоновкиДанных"),
    ("ВариантПользовательскогоПоляВыборКомпоновкиДанных|DataCompositionUserFieldCaseVariant", "Отбор|Filter@ОтборКомпоновкиДанных Значение|Value ПредставлениеЗначения|ValuePresentation= Использование|Use+", ""),
    ("КоллекцияЭлементовСтруктурыНастроекКомпоновкиДанных|DataCompositionSettingStructureItemCollection", "РежимОтображения|ViewMode ИдентификаторПользовательскойНастройки|UserSettingID= ПредставлениеПользовательскойНастройки|UserSettingPresentation=", "ГруппировкаКомпоновкиДанных"),
    ("ГруппировкаКомпоновкиДанных|DataCompositionGroup", "Имя|Name= Идентификатор|ID= Состояние|State Использование|Use+ ПоляГруппировки|GroupFields@ПоляГруппировкиКомпоновкиДанных Выбор|Selection@ВыбранныеПоляКомпоновкиДанных Отбор|Filter@ОтборКомпоновкиДанных Порядок|Order@ПорядокКомпоновкиДанных УсловноеОформление|ConditionalAppearance@УсловноеОформлениеКомпоновкиДанных ПараметрыВывода|OutputParameters@ЗначенияПараметровВыводаКомпоновкиДанных Структура|Structure@КоллекцияЭлементовСтруктурыНастроекКомпоновкиДанных РежимОтображения|ViewMode ИдентификаторПользовательскойНастройки|UserSettingID= ПредставлениеПользовательскойНастройки|UserSettingPresentation=", ""),
    ("ТаблицаКомпоновкиДанных|DataCompositionTable", "Имя|Name= Идентификатор|ID= Использование|Use+ Строки|Rows@КоллекцияГруппировокТаблицыКомпоновкиДанных Колонки|Columns@КоллекцияГруппировокТаблицыКомпоновкиДанных Выбор|Selection@ВыбранныеПоляКомпоновкиДанных УсловноеОформление|ConditionalAppearance@УсловноеОформлениеКомпоновкиДанных ПараметрыВывода|OutputParameters@ЗначенияПараметровВыводаКомпоновкиДанных РежимОтображения|ViewMode ИдентификаторПользовательскойНастройки|UserSettingID= ПредставлениеПользовательскойНастройки|UserSettingPresentation=", ""),
    ("ДиаграммаКомпоновкиДанных|DataCompositionChart", "Имя|Name= Идентификатор|ID= Использование|Use+ Точки|Points@КоллекцияГруппировокТаблицыКомпоновкиДанных Серии|Series@КоллекцияГруппировокТаблицыКомпоновкиДанных Выбор|Selection@ВыбранныеПоляКомпоновкиДанных УсловноеОформление|ConditionalAppearance@УсловноеОформлениеКомпоновкиДанных ПараметрыВывода|OutputParameters@ЗначенияПараметровВыводаКомпоновкиДанных РежимОтображения|ViewMode ИдентификаторПользовательскойНастройки|UserSettingID= ПредставлениеПользовательскойНастройки|UserSettingPresentation=", ""),
    ("КоллекцияГруппировокТаблицыКомпоновкиДанных|DataCompositionTableStructureItemCollection", "РежимОтображения|ViewMode ИдентификаторПользовательскойНастройки|UserSettingID= ПредставлениеПользовательскойНастройки|UserSettingPresentation=", "ГруппировкаТаблицыКомпоновкиДанных"),
    ("ГруппировкаТаблицыКомпоновкиДанных|DataCompositionTableGroup", "Имя|Name= Идентификатор|ID= Состояние|State Использование|Use+ ПоляГруппировки|GroupFields@ПоляГруппировкиКомпоновкиДанных Выбор|Selection@ВыбранныеПоляКомпоновкиДанных Отбор|Filter@ОтборКомпоновкиДанных Порядок|Order@ПорядокКомпоновкиДанных УсловноеОформление|ConditionalAppearance@УсловноеОформлениеКомпоновкиДанных ПараметрыВывода|OutputParameters@ЗначенияПараметровВыводаКомпоновкиДанных Структура|Structure@КоллекцияГруппировокТаблицыКомпоновкиДанных РежимОтображения|ViewMode ИдентификаторПользовательскойНастройки|UserSettingID= ПредставлениеПользовательскойНастройки|UserSettingPresentation=", ""),
    ("ПоляГруппировкиКомпоновкиДанных|DataCompositionGroupFields", "", "ПолеГруппировкиКомпоновкиДанных"),
    ("ПолеГруппировкиКомпоновкиДанных|DataCompositionGroupField", "Поле|Field Использование|Use+ ТипГруппировки|GroupType!ТипГруппировкиКомпоновкиДанных.Элементы ТипДополнения|PeriodAdditionType!ТипДополненияПериодаКомпоновкиДанных.БезДополнения", ""),
    ("АвтоПолеГруппировкиКомпоновкиДанных|DataCompositionAutoGroupField", "Использование|Use+", ""),
    ("ВыбранныеПоляКомпоновкиДанных|DataCompositionSelectedFields", "РежимОтображения|ViewMode ИдентификаторПользовательскойНастройки|UserSettingID= ПредставлениеПользовательскойНастройки|UserSettingPresentation=", "ВыбранноеПолеКомпоновкиДанных"),
    ("ВыбранноеПолеКомпоновкиДанных|DataCompositionSelectedField", "Поле|Field Заголовок|Title= Использование|Use+ РежимОтображения|ViewMode", ""),
    ("АвтоВыбранноеПолеКомпоновкиДанных|DataCompositionAutoSelectedField", "Использование|Use+", ""),
    ("ГруппаВыбранныхПолейКомпоновкиДанных|DataCompositionSelectedFieldGroup", "Поле|Field Заголовок|Title= Расположение|Placement!РасположениеПоляКомпоновкиДанных.Авто Использование|Use+", "ВыбранноеПолеКомпоновкиДанных"),
    ("ОтборКомпоновкиДанных|DataCompositionFilter", "ИдентификаторПользовательскойНастройки|UserSettingID= РежимОтображения|ViewMode ПредставлениеПользовательскойНастройки|UserSettingPresentation=", "ЭлементОтбораКомпоновкиДанных"),
    ("ЭлементОтбораКомпоновкиДанных|DataCompositionFilterItem", "ЛевоеЗначение|LeftValue ВидСравнения|ComparisonType!ВидСравненияКомпоновкиДанных.Равно ПравоеЗначение|RightValue Использование|Use+ Представление|Presentation= РежимОтображения|ViewMode Применение|Application ИдентификаторПользовательскойНастройки|UserSettingID= ПредставлениеПользовательскойНастройки|UserSettingPresentation=", ""),
    ("ГруппаЭлементовОтбораКомпоновкиДанных|DataCompositionFilterItemGroup", "ТипГруппы|GroupType!ТипГруппыЭлементовОтбораКомпоновкиДанных.ГруппаИ Использование|Use+ Представление|Presentation= РежимОтображения|ViewMode Применение|Application ИдентификаторПользовательскойНастройки|UserSettingID= ПредставлениеПользовательскойНастройки|UserSettingPresentation=", "ЭлементОтбораКомпоновкиДанных"),
    ("ПорядокКомпоновкиДанных|DataCompositionOrder", "ИдентификаторПользовательскойНастройки|UserSettingID= РежимОтображения|ViewMode ПредставлениеПользовательскойНастройки|UserSettingPresentation=", "ЭлементПорядкаКомпоновкиДанных"),
    ("ЭлементПорядкаКомпоновкиДанных|DataCompositionOrderItem", "Поле|Field ТипУпорядочивания|OrderType!НаправлениеСортировкиКомпоновкиДанных.Возр Использование|Use+ РежимОтображения|ViewMode", ""),
    ("АвтоЭлементПорядкаКомпоновкиДанных|DataCompositionAutoOrderItem", "Использование|Use+", ""),
    ("УсловноеОформлениеКомпоновкиДанных|DataCompositionConditionalAppearance", "ИдентификаторПользовательскойНастройки|UserSettingID= РежимОтображения|ViewMode ПредставлениеПользовательскойНастройки|UserSettingPresentation=", "ЭлементУсловногоОформленияКомпоновкиДанных"),
    ("ЭлементУсловногоОформленияКомпоновкиДанных|DataCompositionConditionalAppearanceItem", "Поля|Fields@ОформляемыеПоляКомпоновкиДанных Отбор|Filter@ОтборКомпоновкиДанных Оформление|Appearance@ОформлениеКомпоновкиДанных Использование|Use+ Представление|Presentation= РежимОтображения|ViewMode ИспользоватьВГруппировке|UseInGroup!ИспользованиеУсловногоОформленияКомпоновкиДанных.Использовать ИспользоватьВОбщемИтоге|UseInOverall!ИспользованиеУсловногоОформленияКомпоновкиДанных.Использовать ИспользоватьВЗаголовке|UseInHeader!ИспользованиеУсловногоОформленияКомпоновкиДанных.Использовать ИспользоватьВЗаголовкеПолей|UseInFieldsHeader!ИспользованиеУсловногоОформленияКомпоновкиДанных.Использовать ИспользоватьВОтборе|UseInFilter!ИспользованиеУсловногоОформленияКомпоновкиДанных.Использовать ИспользоватьВПараметрах|UseInParameters!ИспользованиеУсловногоОформленияКомпоновкиДанных.Использовать ИспользоватьВИерархическойГруппировке|UseInHierarchicalGroup!ИспользованиеУсловногоОформленияКомпоновкиДанных.Использовать ИспользоватьВЗаголовкеОбщегоИтога|UseInOverallHeader!ИспользованиеУсловногоОформленияКомпоновкиДанных.Использовать ИспользоватьВЗаголовкеПолейРесурсов|UseInResourceFieldsHeader!ИспользованиеУсловногоОформленияКомпоновкиДанных.Использовать ИспользоватьВЗаголовкеПолейРесурсовОбщегоИтога|UseInOverallResourceFieldsHeader!ИспользованиеУсловногоОформленияКомпоновкиДанных.Использовать ИдентификаторПользовательскойНастройки|UserSettingID= ПредставлениеПользовательскойНастройки|UserSettingPresentation=", ""),
    ("ОформляемыеПоляКомпоновкиДанных|DataCompositionAppearanceFields", "", "ОформляемоеПолеКомпоновкиДанных"),
    ("ОформляемоеПолеКомпоновкиДанных|DataCompositionAppearanceField", "Поле|Field Использование|Use+", ""),
    ("ОформлениеКомпоновкиДанных|DataCompositionAppearance", "", "ЗначениеПараметраКомпоновкиДанных"),
    ("ЗначенияПараметровДанныхКомпоновкиДанных|DataCompositionDataParameterValues", "", "ЗначениеПараметраКомпоновкиДанных"),
    ("ЗначенияПараметровВыводаКомпоновкиДанных|DataCompositionOutputParameterValues", "", "ЗначениеПараметраКомпоновкиДанных"),
    ("ЗначениеПараметраКомпоновкиДанных|DataCompositionParameterValue", "Параметр|Parameter Значение|Value Использование|Use+ РежимОтображения|ViewMode ИдентификаторПользовательскойНастройки|UserSettingID= ПредставлениеПользовательскойНастройки|UserSettingPresentation= ЗначенияВложенныхПараметров|NestedParameterValues@ЗначенияПараметровВыводаКомпоновкиДанных", ""),
    ("КомпоновщикНастроекКомпоновкиДанных|DataCompositionSettingsComposer", "Настройки|Settings@НастройкиКомпоновкиДанных ФиксированныеНастройки|FixedSettings@НастройкиКомпоновкиДанных ДополнительныеСвойства|AdditionalProperties{} Схема|\0schema", ""),
    ("ПользовательскиеНастройкиКомпоновкиДанных|DataCompositionUserSettings", "ДополнительныеСвойства|AdditionalProperties{}", ""),
    ("ИсточникДоступныхНастроекКомпоновкиДанных|DataCompositionAvailableSettingsSource", "Схема|\0schema", ""),
    ("КомпоновщикМакетаКомпоновкиДанных|DataCompositionTemplateComposer", "", ""),
    ("МакетКомпоновкиДанных|DataCompositionTemplate", "НаборыДанных|DataSets ЗначенияПараметров|ParameterValues@ЗначенияПараметровДанныхКомпоновкиДанных Схема|\0schema Настройки|\0settings", ""),
    ("ПроцессорКомпоновкиДанных|DataCompositionProcessor", "Макет|\0template Наборы|\0sets Отдан|\0given", ""),
    ("ЭлементРезультатаКомпоновкиДанных|DataCompositionResultItem", "Макет|\0template Наборы|\0sets ЗначенияПараметров|ParameterValues@ЗначенияПараметровДанныхКомпоновкиДанных", ""),
    ("ПроцессорВыводаРезультатаКомпоновкиДанныхВТабличныйДокумент|DataCompositionResultSpreadsheetDocumentOutputProcessor", "Приемник|\0target ОтображатьПроцентВывода|ShowProgress-", ""),
    ("ПроцессорВыводаРезультатаКомпоновкиДанныхВКоллекциюЗначений|DataCompositionResultValueCollectionOutputProcessor", "Приемник|\0target", ""),
    ("ДанныеРасшифровкиКомпоновкиДанных|DataCompositionDetailsData", "Настройки|Settings", ""),
    ("ГенераторМакетаКомпоновкиДанных|DataCompositionTemplateGenerator", "", ""),
    ("ГенераторМакетаКомпоновкиДанныхДляКоллекцииЗначений|DataCompositionValueCollectionTemplateGenerator", "", ""),
    ("ДоступныеПоляКомпоновкиДанных|DataCompositionAvailableFields", "", ""),
    // `НайтиПараметры()` of a query
    ("ОписаниеПараметровЗапроса|QueryParametersDescription", "", ""), ("ОписаниеПараметраЗапроса|QueryParameterDescription", "Имя|Name= ТипЗначения|ValueType", ""),
    ("ДоступноеПолеКомпоновкиДанных|DataCompositionAvailableField", "Поле|Field Заголовок|Title= ТипЗначения|ValueType Папка|Folder- Ресурс|Resource- Таблица|Table- Родитель|Parent ДоступныеЗначения|AvailableValues ФормаВыбора|ChoiceForm= Формат|Format= ФорматРедактирования|EditFormat= ПараметрыВыбора|ChoiceParameters СвязиПараметровВыбора|ChoiceParameterLinks", ""),
    ("ДоступноеПолеОтбораКомпоновкиДанных|DataCompositionFilterAvailableField", "Поле|Field Заголовок|Title= ТипЗначения|ValueType Папка|Folder- Ресурс|Resource- Таблица|Table- Родитель|Parent ДоступныеЗначения|AvailableValues ФормаВыбора|ChoiceForm= Формат|Format= ФорматРедактирования|EditFormat= ПараметрыВыбора|ChoiceParameters СвязиПараметровВыбора|ChoiceParameterLinks", ""),
    ("ДоступныеПараметрыКомпоновкиДанных|DataCompositionAvailableParameters", "", ""),
    ("ДоступныйПараметрКомпоновкиДанных|DataCompositionAvailableParameter", "Параметр|Parameter Заголовок|Title= Значение|Value ТипЗначения|ValueType ДоступныеЗначения|AvailableValues ДоступенСписокЗначений|ValueListAllowed- ЗапрещатьНезаполненныеЗначения|DenyIncompleteValues- Использование|Use ФормаВыбора|ChoiceForm= Формат|Format= ФорматРедактирования|EditFormat= ПараметрыВыбора|ChoiceParameters СвязиПараметровВыбора|ChoiceParameterLinks", ""),
    ("СтандартныйПериод|StandardPeriod", "Вариант|Variant!ВариантСтандартногоПериода.Произвольный ДатаНачала|StartDate0 ДатаОкончания|EndDate0", ""),
    ("СтандартнаяДатаНачала|StandardBeginningDate", "Вариант|Variant!ВариантСтандартнойДатыНачала.ПроизвольнаяДата Дата|Date0", ""),
];
fn spec(low: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    static ALL: crate::fast::Names<&'static (&'static str, &'static str, &'static str)> = std::sync::OnceLock::new();
    crate::fast::by_name(&ALL, KINDS.iter().map(|k| (k.0, k)), low)
}
/// The Russian name of a kind by either name.
pub fn kind(low: &str) -> Option<&'static str> { spec(low).map(|k| k.0.split('|').next().unwrap_or("")) }
/// Properties of a kind: Russian name, English name, first value.
fn props(kind: &str) -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    spec(&kind.to_lowercase()).map_or("", |k| k.1).split(' ').filter(|p| !p.is_empty()).map(|p| {
        let at = p.find(['+', '-', '=', '@', '!', '{', '0', '#']).unwrap_or(p.len());
        let (r, e) = p[..at].split_once('|').unwrap_or((&p[..at], ""));
        (r, e, &p[at..])
    })
}
pub(crate) fn sys(e: &str, v: &str) -> Value { Value::Sys(e.into(), v.into()) }
pub fn part(o: &Rc<Obj>) -> Option<&Part> { match &**o { Obj::Part(p) => Some(p), _ => None } }
pub fn part_of(v: &Value) -> Option<&Part> { match v { Value::Obj(o) => part(o), _ => None } }
impl Part {
    pub fn new(kind: &str) -> Value {
        let k = spec(&kind.to_lowercase()).expect("a kind of data composition");
        let name = k.0.split('|').next().unwrap_or("");
        let props = props(name).map(|(r, _, d)| {
            let v = match d.chars().next() {
                Some('+') => Value::Bool(true), Some('-') => Value::Bool(false), Some('=') => Value::str(""), Some('0') => Value::Date(0), Some('#') => Value::int(0), Some('{') => Value::obj(Obj::Struct(Default::default())),
                Some('@') => Part::new(&d[1..]), Some('!') => { let (e, v) = d[1..].split_once('.').unwrap_or((d, "")); sys(e, v) } _ => Value::Undefined,
            };
            let s = Sym::new(r);
            Named { name: s.name, low: s.low, value: v }
        }).collect();
        Value::obj(Obj::Part(Box::new(Part { kind: name, props: RefCell::new(props), items: Default::default(), home: RefCell::new(Value::Undefined), up: Default::default() })))
    }
    /// Made again from what was kept: properties this version does not know are left out.
    pub(crate) fn again(kind: &str, props: Vec<(String, Value)>, items: Vec<Value>) -> Option<Value> {
        spec(&kind.to_lowercase())?;
        let v = Part::new(kind);
        let p = part_of(&v)?;
        for (n, x) in props { p.put(&n.to_lowercase(), x) }
        *p.items.borrow_mut() = items;
        Some(v)
    }
    fn slot(&self, low: &str) -> Option<usize> { props(self.kind).position(|(r, e, _)| r.to_lowercase() == low || e.to_lowercase() == low) }
    /// A property by its Russian name in lower case; `Неопределено` if there is no such one.
    pub fn at(&self, low: &str) -> Value { self.props.borrow().iter().find(|p| *p.low == *low).map_or(Value::Undefined, |p| p.value.clone()) }
    pub fn put(&self, low: &str, v: Value) { if let Some(p) = self.props.borrow_mut().iter_mut().find(|p| *p.low == *low) { p.value = v } }
    pub fn str(&self, low: &str) -> String { match self.at(low) { Value::Str(s) => s.to_string(), Value::Sys(_, s) => s.to_string(), _ => String::new() } }
    pub fn on(&self, low: &str) -> bool { matches!(self.at(low), Value::Bool(true)) }
    /// Whether the element is switched on; what has no such switch is.
    pub fn used(&self) -> bool { !matches!(self.at("использование"), Value::Bool(false)) }
    pub fn list(&self) -> Vec<Value> { self.items.borrow().clone() }
    /// Elements of the collection in a property.
    pub fn inside(&self, low: &str) -> Vec<Value> { part_of(&self.at(low)).map(Part::list).unwrap_or_default() }
    /// The name of a named element: a data set, a parameter, a variant, a group.
    fn label(&self) -> String { ["имя", "путькданным", "параметр"].iter().map(|n| self.str(n)).find(|s| !s.is_empty()).unwrap_or_default() }
    /// The value of a parameter in a collection of them.
    pub fn param(&self, low: &str) -> Option<Value> { self.items.borrow().iter().find(|p| part_of(p).is_some_and(|p| p.str("параметр").to_lowercase() == low)).cloned() }
    pub fn set_param(&self, name: &str, v: Value) {
        let p = self.param(&name.to_lowercase()).unwrap_or_else(|| { let p = Part::new("ЗначениеПараметраКомпоновкиДанных"); part_of(&p).expect("a part").put("параметр", sys("ПараметрКомпоновкиДанных", name)); self.items.borrow_mut().push(p.clone()); p });
        if let Some(p) = part_of(&p) { p.put("значение", v); p.put("использование", Value::Bool(true)) }
    }
}
/// Remembers what an element or a collection was taken from.
pub(crate) fn from(o: &Rc<Obj>, v: Value) -> Value { if let (Some(p), Value::Obj(x)) = (part_of(&v), &v) { if !Rc::ptr_eq(x, o) { *p.up.borrow_mut() = Rc::downgrade(o) } } v }
/// `Родитель`: a group of the same collection, or whose structure it is in; `Неопределено` at the top of a filter, an order or fields.
fn parent(p: &Part) -> Value {
    let Some(o) = p.up.borrow().upgrade() else { return Value::Undefined };
    let Some(u) = part(&o) else { return Value::Undefined };
    if u.kind.starts_with("Коллекция") { return u.up.borrow().upgrade().map_or(Value::Undefined, Value::Obj) }
    if u.kind.starts_with("ГруппаЭ") || u.kind.starts_with("ГруппаВ") { Value::Obj(o) } else { Value::Undefined }
}
/// A copy that shares nothing but the values.
pub fn copy(v: &Value) -> Value {
    let Some(p) = part_of(v) else { return v.clone() };
    let props = p.props.borrow().iter().map(|n| Named { name: n.name.clone(), low: n.low.clone(), value: copy(&n.value) }).collect();
    Value::obj(Obj::Part(Box::new(Part { kind: p.kind, props: RefCell::new(props), items: RefCell::new(p.items.borrow().iter().map(copy).collect()), home: p.home.clone(), up: Default::default() })))
}

// ---- standard periods

/// The dates of `ВариантСтандартногоПериода`: by today, both ends belong to it.
pub fn period(variant: &str, today: i64) -> Option<(i64, i64)> {
    let unit = |p: &str, k: i64| { let s = value::trunc(today, p).unwrap_or(today); let step = |t: i64, n: i64| match p { "день" => t + n * DAY, "неделя" => t + n * 7 * DAY, "месяц" => value::add_month(t, n), "квартал" => value::add_month(t, 3 * n), "полугодие" => value::add_month(t, 6 * n), _ => value::add_month(t, 12 * n) }; (step(s, k), step(s, k + 1) - 1) };
    let day = value::trunc(today, "день").unwrap_or(today);
    let end = day + DAY - 1;
    const UNITS: [(&str, &str); 6] = [("дня", "день"), ("недели", "неделя"), ("месяца", "месяц"), ("квартала", "квартал"), ("полугодия", "полугодие"), ("года", "год")];
    let low = variant.to_lowercase();
    Some(match low.as_str() {
        "сегодня" => unit("день", 0), "вчера" => unit("день", -1), "завтра" => unit("день", 1), "последние7дней" => (day - 6 * DAY, end), "следующие7дней" => (day + DAY, end + 7 * DAY),
        "прошлыймесяцдотакойжедаты" => (unit("месяц", -1).0, value::add_month(day, -1) + DAY - 1), "прошлыйгоддотакойжедаты" => (unit("год", -1).0, value::add_month(day, -12) + DAY - 1), "прошлыйкварталдотакойжедаты" => (unit("квартал", -1).0, value::add_month(day, -3) + DAY - 1), "прошлаянеделядотакогожеднянедели" => (unit("неделя", -1).0, end - 7 * DAY),
        _ => {
            if let Some(u) = low.strip_prefix("сначалаэтого").or_else(|| low.strip_prefix("сначалаэтой")) { return UNITS.iter().find(|x| x.0 == u).map(|x| (unit(x.1, 0).0, end)); }
            if let Some(u) = low.strip_prefix("доконцаэтого").or_else(|| low.strip_prefix("доконцаэтой")) { return UNITS.iter().find(|x| x.0 == u).map(|x| (day, unit(x.1, 0).1)); }
            let (k, u) = [("прошлый", -1), ("прошлая", -1), ("прошлое", -1), ("этот", 0), ("эта", 0), ("это", 0), ("следующий", 1), ("следующая", 1), ("следующее", 1)].iter().find_map(|(p, k)| Some((*k, low.strip_prefix(p)?)))?;
            UNITS.iter().find(|x| x.1 == u).map(|x| unit(x.1, k))?
        }
    })
}
fn beginning(variant: &str, today: i64) -> Option<i64> {
    let low = variant.to_lowercase();
    let rest = low.strip_prefix("начало")?;
    let (k, u) = [("прошлого", -1), ("прошлой", -1), ("этого", 0), ("этой", 0), ("следующего", 1), ("следующей", 1)].iter().find_map(|(p, k)| Some((*k, rest.strip_prefix(p)?)))?;
    let p = match (u, k) { ("дня", -1) => "Вчера", ("дня", 0) => "Сегодня", ("дня", _) => "Завтра", _ => return period(&format!("{}{}", ["Прошлый", "Этот", "Следующий"][(k + 1) as usize], match u { "недели" => "неделя", "месяца" => "месяц", "квартала" => "квартал", "полугодия" => "полугодие", _ => "год" }), today).map(|p| p.0) };
    period(p, today).map(|p| p.0)
}
/// The start, the end or the date of a standard period.
fn period_get(p: &Part, low: &str) -> Option<Value> {
    let v = p.str("вариант");
    match (p.kind, low) {
        ("СтандартныйПериод", "датаначала") => Some(period(&v, value::now()).map_or_else(|| p.at(low), |x| Value::Date(x.0))),
        ("СтандартныйПериод", "датаокончания") => Some(period(&v, value::now()).map_or_else(|| p.at(low), |x| Value::Date(x.1))),
        ("СтандартнаяДатаНачала", "дата") => Some(beginning(&v, value::now()).map_or_else(|| p.at(low), Value::Date)),
        _ => None,
    }
}
/// What a person reads: the name of the variant, or both days.
pub(crate) fn period_text(v: &Value) -> Option<String> {
    let p = part_of(v).filter(|p| p.kind == "СтандартныйПериод")?;
    let name = p.str("вариант");
    if name != "Произвольный" { return Some(crate::change::title_of(&name)) }
    let day = |n: &str| match p.at(n) { Value::Date(d) if d != 0 => value::date_text(d, "dd.MM.yyyy"), _ => String::new() };
    let (a, b) = (day("датаначала"), day("датаокончания"));
    Some(if a.is_empty() && b.is_empty() { a } else { format!("{a} - {b}") })
}
pub fn new_period(variant: &str, start: i64, end: i64) -> Value {
    let v = Part::new("СтандартныйПериод");
    if let Some(p) = part_of(&v) { p.put("вариант", sys("ВариантСтандартногоПериода", variant)); p.put("датаначала", Value::Date(start)); p.put("датаокончания", Value::Date(end)) }
    v
}

// ---- reading

fn xtype<'a>(n: N<'a, '_>) -> &'a str { n.attribute(("http://www.w3.org/2001/XMLSchema-instance", "type")).unwrap_or("").rsplit(':').next().unwrap_or("") }
fn each<'a, 'b>(n: N<'a, 'b>, t: &'static str) -> impl Iterator<Item = N<'a, 'b>> { n.children().filter(move |c| c.tag_name().name() == t) }
fn text(cfg: &Config, n: N, t: &str) -> String { child(n, t).map(|c| if xtype(c) == "LocalStringType" || each(c, "item").next().is_some() { cfg.say(c) } else { c.text().unwrap_or("").trim().into() }).unwrap_or_default() }
/// A value by its type in the file.
fn val(cfg: &Config, n: N) -> Value {
    let t = n.text().unwrap_or("").trim();
    match xtype(n) {
        "LocalStringType" => Value::str(&cfg.say(n)),
        "Field" => sys("ПолеКомпоновкиДанных", t),
        "DesignTimeValue" => crate::form::named_value(cfg, t).unwrap_or(Value::Undefined),
        "Color" => Value::Sys("Цвет".into(), crate::sheet::color(cfg, t).map_or(String::new(), |c| format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])).into()),
        "Font" => crate::sheet::font_node(cfg, n),
        "StandardPeriod" => {
            let v = txt(n, "variant");
            let d = |t: &str| value::parse_date(&txt(n, t).chars().filter(char::is_ascii_digit).collect::<String>()).unwrap_or(0);
            new_period(crate::builtins::enum_value("ВариантСтандартногоПериода", &v.to_lowercase()).unwrap_or("Произвольный"), d("startDate"), d("endDate"))
        }
        "StandardBeginningDate" => {
            let p = Part::new("СтандартнаяДатаНачала");
            if let Some(p) = part_of(&p) {
                p.put("вариант", sys("ВариантСтандартнойДатыНачала", crate::builtins::enum_value("ВариантСтандартнойДатыНачала", &txt(n, "variant").to_lowercase()).unwrap_or("ПроизвольнаяДата")));
                p.put("дата", value::parse_date(&txt(n, "date").chars().filter(char::is_ascii_digit).collect::<String>()).map_or(Value::Date(0), Value::Date));
            }
            p
        }
        "ValueListType" => { let t = crate::form::choice_table(); for i in each(n, "item") { if let Some(v) = child(i, "value") { t.push(vec![val(cfg, v), Value::str(&text(cfg, i, "presentation")), Value::Bool(false), Value::Undefined]); } } Value::obj(Obj::Choice(t)) }
        "" if n.attributes().any(|a| a.name() == "nil") => Value::Undefined,
        k => match crate::builtins::enum_en(&k.to_lowercase(), &t.to_lowercase()) { Some((e, v)) => sys(e, v), None => crate::form::design_value(cfg, n) },
    }
}
fn use_of(p: &Part, n: N) { if txt(n, "use") == "false" { p.put("использование", Value::Bool(false)) } }
fn user_of(cfg: &Config, p: &Part, n: N) {
    p.put("идентификаторпользовательскойнастройки", Value::str(&txt(n, "userSettingID")));
    p.put("представлениепользовательскойнастройки", Value::str(&text(cfg, n, "userSettingPresentation")));
    let mode = txt(n, "viewMode");
    if let Some(m) = crate::builtins::enum_value("РежимОтображенияЭлементаНастройкиКомпоновкиДанных", &mode.to_lowercase()) { p.put("режимотображения", sys("РежимОтображенияЭлементаНастройкиКомпоновкиДанных", m)) }
}
fn enum_put(p: &Part, low: &str, e: &str, n: N, t: &str) { if let Some(v) = crate::builtins::enum_value(e, &txt(n, t).to_lowercase()) { p.put(low, sys(e, v)) } }
fn field(p: &Part, low: &str, t: &str) { p.put(low, sys("ПолеКомпоновкиДанных", t)) }
fn make(kind: &str, f: impl FnOnce(&Part)) -> Value { let v = Part::new(kind); if let Some(p) = part_of(&v) { f(p) } v }
fn read_params(cfg: &Config, to: &Part, n: Option<N>) {
    for i in n.iter().flat_map(|n| each(*n, "item")) {
        let v: Vec<Value> = each(i, "value").map(|v| val(cfg, v)).collect();
        let one = make("ЗначениеПараметраКомпоновкиДанных", |p| {
            p.put("параметр", sys("ПараметрКомпоновкиДанных", &txt(i, "parameter")));
            p.put("значение", match v.len() { 0 => Value::Undefined, 1 => v[0].clone(), _ => list_of(v) });
            use_of(p, i);
            user_of(cfg, p, i);
        });
        to.items.borrow_mut().push(one);
        // `ТипДиаграммы.ВидПодписей` stands inside of `ТипДиаграммы`
        read_params(cfg, to, Some(i));
    }
}
pub(crate) fn list_of(v: Vec<Value>) -> Value { let t = crate::form::choice_table(); for v in v { t.push(vec![v, Value::str(""), Value::Bool(false), Value::Undefined]); } Value::obj(Obj::Choice(t)) }
fn read_filter(cfg: &Config, to: &Part, n: Option<N>) {
    let Some(n) = n else { return };
    if to.kind == "ОтборКомпоновкиДанных" { user_of(cfg, to, n) }
    for i in each(n, "item") {
        let v = if xtype(i) == "FilterItemGroup" { make("ГруппаЭлементовОтбораКомпоновкиДанных", |p| { enum_put(p, "типгруппы", "ТипГруппыЭлементовОтбораКомпоновкиДанных", i, "groupType"); read_filter(cfg, p, Some(i)); use_of(p, i); user_of(cfg, p, i); p.put("представление", Value::str(&text(cfg, i, "presentation"))) }) } else {
            make("ЭлементОтбораКомпоновкиДанных", |p| {
                p.put("левоезначение", child(i, "left").map_or(Value::Undefined, |l| val(cfg, l)));
                enum_put(p, "видсравнения", "ВидСравненияКомпоновкиДанных", i, "comparisonType");
                let r: Vec<Value> = each(i, "right").map(|v| val(cfg, v)).collect();
                p.put("правоезначение", match r.len() { 0 => Value::Undefined, 1 => r[0].clone(), _ => list_of(r) });
                p.put("представление", Value::str(&text(cfg, i, "presentation")));
                use_of(p, i);
                user_of(cfg, p, i);
            })
        };
        to.items.borrow_mut().push(v);
    }
}
fn read_selection(cfg: &Config, to: &Part, n: Option<N>) {
    if let Some(n) = n { user_of(cfg, to, n) }
    for i in n.iter().flat_map(|n| each(*n, "item")) {
        let title = { let t = text(cfg, i, "lwsTitle"); if t.is_empty() { text(cfg, i, "title") } else { t } };
        let v = match xtype(i) {
            "SelectedItemAuto" => make("АвтоВыбранноеПолеКомпоновкиДанных", |p| use_of(p, i)),
            "SelectedItemFolder" => make("ГруппаВыбранныхПолейКомпоновкиДанных", |p| { p.put("заголовок", Value::str(&title)); enum_put(p, "расположение", "РасположениеПоляКомпоновкиДанных", i, "placement"); read_selection(cfg, p, Some(i)); use_of(p, i) }),
            _ => make("ВыбранноеПолеКомпоновкиДанных", |p| { field(p, "поле", &txt(i, "field")); p.put("заголовок", Value::str(&title)); use_of(p, i) }),
        };
        to.items.borrow_mut().push(v);
    }
}
fn read_order(cfg: &Config, to: &Part, n: Option<N>) {
    if let Some(n) = n { user_of(cfg, to, n) }
    for i in n.iter().flat_map(|n| each(*n, "item")) {
        let v = if xtype(i) == "OrderItemAuto" { make("АвтоЭлементПорядкаКомпоновкиДанных", |p| use_of(p, i)) } else { make("ЭлементПорядкаКомпоновкиДанных", |p| { field(p, "поле", &txt(i, "field")); enum_put(p, "типупорядочивания", "НаправлениеСортировкиКомпоновкиДанных", i, "orderType"); use_of(p, i) }) };
        to.items.borrow_mut().push(v);
    }
}
fn read_looks(cfg: &Config, to: &Part, n: Option<N>) {
    if let Some(n) = n { user_of(cfg, to, n) }
    for i in n.iter().flat_map(|n| each(*n, "item")) {
        let v = make("ЭлементУсловногоОформленияКомпоновкиДанных", |p| {
            if let Some(f) = part_of(&p.at("поля")) { for x in child(i, "selection").iter().flat_map(|s| each(*s, "item")) { f.items.borrow_mut().push(make("ОформляемоеПолеКомпоновкиДанных", |p| { field(p, "поле", &txt(x, "field")); use_of(p, x) })) } }
            if let Some(f) = part_of(&p.at("отбор")) { read_filter(cfg, f, child(i, "filter")) }
            if let Some(f) = part_of(&p.at("оформление")) { read_params(cfg, f, child(i, "appearance")) }
            p.put("представление", Value::str(&text(cfg, i, "presentation")));
            use_of(p, i);
            for (low, t) in [("использоватьвгруппировке", "useInGroup"), ("использоватьвзаголовкеобщегоитога", "useInOverallHeader"), ("использоватьвзаголовкеполейресурсов", "useInResourceFieldsHeader"), ("использоватьвзаголовкеполейресурсовобщегоитога", "useInOverallResourceFieldsHeader"), ("использоватьвобщемитоге", "useInOverall"), ("использоватьвзаголовке", "useInHeader"), ("использоватьвзаголовкеполей", "useInFieldsHeader"), ("использоватьвотборе", "useInFilter"), ("использоватьвпараметрах", "useInParameters"), ("использоватьвиерархическойгруппировке", "useInHierarchicalGroup")] { if txt(i, t) == "DontUse" { p.put(low, sys("ИспользованиеУсловногоОформленияКомпоновкиДанных", "НеИспользовать")) } }
        });
        to.items.borrow_mut().push(v);
    }
}
/// `ConditionalAppearance` of a form.
pub(crate) fn looks_of(cfg: &Config, n: N) -> Value { make("УсловноеОформлениеКомпоновкиДанных", |p| read_looks(cfg, p, Some(n))) }
pub(crate) fn order_item(f: &str, down: bool) -> Value { make("ЭлементПорядкаКомпоновкиДанных", |p| { field(p, "поле", f); p.put("типупорядочивания", sys("НаправлениеСортировкиКомпоновкиДанных", if down { "Убыв" } else { "Возр" })) }) }
pub(crate) fn order_of(p: &Part) -> Vec<(String, bool)> { p.list().iter().filter_map(part_of).filter(|p| p.used() && !p.str("поле").is_empty()).map(|p| (p.str("поле"), p.str("типупорядочивания") == "Убыв")).collect() }
/// Fields a person has made: an expression, or a choice of a value by conditions.
fn read_user_fields(cfg: &Config, to: &Part, n: Option<N>) {
    let title = |i: N| { let t = text(cfg, i, "lwsTitle"); if t.is_empty() { text(cfg, i, "title") } else { t } };
    for i in n.iter().flat_map(|n| each(*n, "item")) {
        let v = if xtype(i) == "UserFieldCase" { make("ПользовательскоеПолеВыборКомпоновкиДанных", |p| {
            if let Some(v) = part_of(&p.at("варианты")) {
                for x in i.children().filter(|c| matches!(c.tag_name().name(), "item" | "case" | "variant")) {
                    v.items.borrow_mut().push(make("ВариантПользовательскогоПоляВыборКомпоновкиДанных", |p| {
                        if let Some(f) = part_of(&p.at("отбор")) { read_filter(cfg, f, child(x, "filter")) }
                        p.put("значение", child(x, "value").map_or(Value::Undefined, |v| val(cfg, v)));
                        let t = ["lwsPresentationValue", "presentationValue", "valuePresentation"].iter().map(|t| text(cfg, x, t)).find(|t| !t.is_empty()).unwrap_or_default();
                        p.put("представлениезначения", Value::str(&t));
                        use_of(p, x);
                    }));
                }
            }
        }) } else { make("ПользовательскоеПолеВыражениеКомпоновкиДанных", |p| {
            for (low, t) in [("выражениедетальныхзаписей", "detailExpression"), ("выражениеитоговыхзаписей", "totalExpression"), ("представлениевыражениядетальныхзаписей", "detailExpressionPresentation"), ("представлениевыраженияитоговыхзаписей", "totalExpressionPresentation")] { p.put(low, Value::str(&txt(i, t))) }
        }) };
        if let Some(p) = part_of(&v) { p.put("путькданным", Value::str(&txt(i, "dataPath"))); p.put("заголовок", Value::str(&title(i))); use_of(p, i) }
        to.items.borrow_mut().push(v);
    }
}
/// What settings, groups, tables and charts have in common.
fn read_common(cfg: &Config, p: &Part, n: N) {
    p.put("имя", Value::str(&txt(n, "name")));
    use_of(p, n);
    user_of(cfg, p, n);
    let at = |low: &str| p.at(low);
    if let Some(x) = part_of(&at("выбор")) { read_selection(cfg, x, child(n, "selection")) }
    if let Some(x) = part_of(&at("пользовательскиеполя")) { read_user_fields(cfg, x, child(n, "userFields")) }
    if let Some(x) = part_of(&at("отбор")) { read_filter(cfg, x, child(n, "filter")) }
    if let Some(x) = part_of(&at("порядок")) { read_order(cfg, x, child(n, "order")) }
    if let Some(x) = part_of(&at("условноеоформление")) { read_looks(cfg, x, child(n, "conditionalAppearance")) }
    if let Some(x) = part_of(&at("параметрывывода")) { read_params(cfg, x, child(n, "outputParameters")) }
    if let Some(x) = part_of(&at("параметрыданных")) { read_params(cfg, x, child(n, "dataParameters")) }
    if let Some(g) = part_of(&at("полягруппировки")) {
        for i in child(n, "groupItems").iter().flat_map(|g| each(*g, "item")) {
            let v = if xtype(i) == "GroupItemAuto" { make("АвтоПолеГруппировкиКомпоновкиДанных", |p| use_of(p, i)) } else {
                make("ПолеГруппировкиКомпоновкиДанных", |p| { field(p, "поле", &txt(i, "field")); enum_put(p, "типгруппировки", "ТипГруппировкиКомпоновкиДанных", i, "groupType"); enum_put(p, "типдополнения", "ТипДополненияПериодаКомпоновкиДанных", i, "periodAdditionType"); use_of(p, i) })
            };
            g.items.borrow_mut().push(v);
        }
    }
    let inner = p.kind == "ГруппировкаТаблицыКомпоновкиДанных";
    // collections of the structure have no element of their own
    for (low, t) in [("структура", "itemsUserSettingID"), ("строки", "rowsUserSettingID"), ("колонки", "columnsUserSettingID"), ("точки", "pointsUserSettingID"), ("серии", "seriesUserSettingID")] { if let Some(s) = part_of(&at(low)) { s.put("идентификаторпользовательскойнастройки", Value::str(&txt(n, t))) } }
    if let Some(s) = part_of(&at("структура")) { for i in each(n, "item") { let v = read_item(cfg, i, inner); s.items.borrow_mut().push(v) } }
    for (low, t) in [("строки", "row"), ("колонки", "column"), ("точки", "point"), ("серии", "series")] { if let Some(s) = part_of(&at(low)) { for i in each(n, t) { let v = read_item(cfg, i, true); s.items.borrow_mut().push(v) } } }
}
fn read_item(cfg: &Config, n: N, of_table: bool) -> Value {
    let k = match xtype(n) { "StructureItemTable" => "ТаблицаКомпоновкиДанных", "StructureItemChart" => "ДиаграммаКомпоновкиДанных", _ if of_table => "ГруппировкаТаблицыКомпоновкиДанных", _ => "ГруппировкаКомпоновкиДанных" };
    make(k, |p| read_common(cfg, p, n))
}
pub(crate) fn settings(cfg: &Config, n: N) -> Value { make("НастройкиКомпоновкиДанных", |p| read_common(cfg, p, n)) }
/// `useRestriction` of a field and of what lies under it.
fn read_limits(p: &Part, n: N) {
    for (low, t) in [("ограничениеиспользования", "useRestriction"), ("ограничениеиспользованияреквизитов", "attributeUseRestriction")] {
        let (Some(to), Some(n)) = (part_of(&p.at(low)).map(|_| p.at(low)), child(n, t)) else { continue };
        if let Some(to) = part_of(&to) { for (low, t) in [("поле", "field"), ("условие", "condition"), ("группировка", "group"), ("порядок", "order")] { to.put(low, Value::Bool(txt(n, t) == "true")) } }
    }
}
fn read_set(cfg: &Config, n: N) -> Value {
    let k = match xtype(n) { "DataSetObject" => "НаборДанныхОбъектСхемыКомпоновкиДанных", "DataSetUnion" => "НаборДанныхОбъединениеСхемыКомпоновкиДанных", _ => "НаборДанныхЗапросСхемыКомпоновкиДанных" };
    make(k, |p| {
        p.put("имя", Value::str(&txt(n, "name")));
        p.put("запрос", Value::str(child(n, "query").and_then(|q| q.text()).unwrap_or("")));
        p.put("имяобъекта", Value::str(&txt(n, "objectName")));
        if let Some(i) = part_of(&p.at("элементы")) { for x in each(n, "item") { let v = read_set(cfg, x); i.items.borrow_mut().push(v) } }
        if let Some(f) = part_of(&p.at("поля")) {
            for x in each(n, "field").filter(|x| xtype(*x) == "DataSetFieldField") {
                let v = make("ПолеНабораДанныхСхемыКомпоновкиДанных", |p| {
                    p.put("поле", Value::str(&txt(x, "field")));
                    p.put("путькданным", Value::str(&txt(x, "dataPath")));
                    p.put("заголовок", Value::str(&text(cfg, x, "title")));
                    p.put("выражениепредставления", Value::str(&txt(x, "presentationExpression")));
                    if let (Some(r), Some(to)) = (child(x, "role"), part_of(&p.at("роль"))) { read_role(to, r) }
                    // the first word tells the direction
                    p.put("выраженияупорядочивания", Value::str(&each(x, "orderExpression").map(|o| format!("{} {}", txt(o, "orderType"), txt(o, "expression"))).next().unwrap_or_default()));
                    if let Some(a) = part_of(&p.at("оформление")) { read_params(cfg, a, child(x, "appearance")) }
                    read_limits(p, x);
                });
                f.items.borrow_mut().push(v);
            }
        }
    })
}
fn read_role(p: &Part, r: N) {
    for (at, tag) in [("измерение", "dimension"), ("реквизитизмерения", "dimensionAttribute"), ("остаток", "balance"), ("счет", "account"), ("игнорироватьзначенияnull", "ignoreNullsInGroups"), ("обязательное", "required")] { p.put(at, Value::Bool(txt(r, tag) == "true")) }
    for (at, tag) in [("родительскоеизмерение", "parentDimension"), ("группаостатка", "balanceGroupName"), ("выражениевидасчета", "accountTypeExpression"), ("полесчета", "accountField")] { p.put(at, Value::str(&txt(r, tag))) }
    p.put("номерпериода", Value::int(txt(r, "periodNumber").parse().unwrap_or(0)));
    enum_put(p, "типпериода", "ТипПериодаКомпоновкиДанных", r, "periodType"); enum_put(p, "типостатка", "ТипОстаткаКомпоновкиДанных", r, "balanceType"); enum_put(p, "типбухгалтерскогоостатка", "ТипБухгалтерскогоОстаткаКомпоновкиДанных", r, "accountingBalanceType");
}
/// What the role of a field means for totals: "opening" and "closing" balance, "period", "dimension" or nothing.
pub(crate) fn role_of(field: &Part) -> &'static str {
    let r = field.at("роль");
    let Some(r) = part_of(&r) else { return "" };
    if r.on("остаток") { if r.str("типостатка") == "КонечныйОстаток" { "closing" } else { "opening" } } else if matches!(r.at("номерпериода"), Value::Num(n) if !n.is_zero()) { "period" } else if r.on("измерение") { "dimension" } else { "" }
}
/// Reads a template of the type `DataCompositionSchema`.
pub fn read(cfg: &Config, path: &Path) -> Result<Value, String> {
    let t = crate::meta::read(path)?;
    let d = crate::meta::parse(path, &t)?;
    Ok(schema(cfg, d.root_element()))
}
fn schema(cfg: &Config, r: N) -> Value {
    make("СхемаКомпоновкиДанных", |s| {
        let add = |low: &str, v: Value| if let Some(p) = part_of(&s.at(low)) { p.items.borrow_mut().push(v) };
        for n in each(r, "dataSource") { add("источникиданных", make("ИсточникДанныхСхемыКомпоновкиДанных", |p| { p.put("имя", Value::str(&txt(n, "name"))); p.put("типисточникаданных", Value::str(&txt(n, "dataSourceType"))) })) }
        for n in each(r, "dataSet") { add("наборыданных", read_set(cfg, n)) }
        for n in each(r, "dataSetLink") {
            add("связинаборовданных", make("СвязьНаборовДанныхСхемыКомпоновкиДанных", |p| {
                for (low, t) in [("наборданныхисточник", "sourceDataSet"), ("наборданныхприемник", "destinationDataSet"), ("выражениеисточник", "sourceExpression"), ("выражениеприемник", "destinationExpression"), ("параметр", "parameter")] { p.put(low, Value::str(&txt(n, t))) }
                p.put("обязательная", Value::Bool(txt(n, "required") != "false"));
            }));
        }
        for n in each(r, "calculatedField") {
            add("вычисляемыеполя", make("ВычисляемоеПолеСхемыКомпоновкиДанных", |p| {
                for (low, t) in [("путькданным", "dataPath"), ("выражение", "expression"), ("выражениепредставления", "presentationExpression")] { p.put(low, Value::str(&txt(n, t))) }
                p.put("заголовок", Value::str(&text(cfg, n, "title")));
                if let Some(a) = part_of(&p.at("оформление")) { read_params(cfg, a, child(n, "appearance")) }
                read_limits(p, n);
            }));
        }
        for n in each(r, "totalField") {
            add("поляитога", make("ПолеИтогаСхемыКомпоновкиДанных", |p| {
                for (low, t) in [("путькданным", "dataPath"), ("выражение", "expression")] { p.put(low, Value::str(&txt(n, t))) }
                p.put("группировки", Value::obj(Obj::Array(RefCell::new(each(n, "group").filter_map(|g| g.text()).map(|g| Value::str(g.trim())).collect()))));
            }));
        }
        for n in each(r, "parameter") {
            add("параметры", make("ПараметрСхемыКомпоновкиДанных", |p| {
                p.put("имя", Value::str(&txt(n, "name")));
                p.put("выражение", Value::str(&txt(n, "expression")));
                p.put("заголовок", Value::str(&text(cfg, n, "title")));
                let v: Vec<Value> = each(n, "value").map(|v| val(cfg, v)).collect();
                p.put("значение", match v.len() { 0 => Value::Undefined, 1 => v[0].clone(), _ => list_of(v) });
                for (low, t) in [("ограничениеиспользования", "useRestriction"), ("доступенсписокзначений", "valueListAllowed"), ("запрещатьнезаполненныезначения", "denyIncompleteValues")] { p.put(low, Value::Bool(txt(n, t) == "true")) }
                if txt(n, "use") == "Always" { p.put("использование", sys("ИспользованиеПараметраКомпоновкиДанных", "Всегда")) }
                if let Some(t) = child(n, "valueType") {
                    // the periods are not types of the database
                    let std = each(t, "Type").filter_map(|x| x.text()).find_map(|x| kind(&x.trim().rsplit(':').next()?.to_lowercase()));
                    p.put("типзначения", match std { Some(k) => Value::Type(k.to_lowercase().into()), None => Value::obj(Obj::Types(crate::meta::type_of(cfg, t))) });
                    if let (Some(k), Value::Undefined) = (std, p.at("значение")) { p.put("значение", Part::new(k)) }
                }
                let choices: Vec<Value> = each(n, "availableValue").filter_map(|a| { let v = val(cfg, child(a, "value")?); let t = text(cfg, a, "presentation"); Some(Value::obj(Obj::KeyValue(v, Value::str(&t)))) }).collect();
                if !choices.is_empty() { p.put("доступныезначения", Value::obj(Obj::Array(RefCell::new(choices)))) }
            }));
        }
        for n in each(r, "settingsVariant") {
            let set = child(n, "settings").map_or_else(|| Part::new("НастройкиКомпоновкиДанных"), |x| settings(cfg, x));
            if part_of(&s.at("вариантынастроек")).is_some_and(|v| v.items.borrow().is_empty()) { s.put("настройкипоумолчанию", set.clone()) }
            add("вариантынастроек", make("ВариантНастроекКомпоновкиДанных", |p| { p.put("имя", Value::str(&txt(n, "name"))); p.put("представление", Value::str(&text(cfg, n, "presentation"))); p.put("настройки", set) }));
        }
    })
}

// ---- the language

/// Elements a person may change: they have an identifier.
fn user_items(v: &Value, out: &mut Vec<Value>) {
    let Some(p) = part_of(v) else { return };
    if !p.str("идентификаторпользовательскойнастройки").is_empty() { out.push(v.clone()) }
    for n in p.props.borrow().iter() { user_items(&n.value, out) }
    for i in p.items.borrow().iter() { user_items(i, out) }
}
/// The settings a report is made with: those of the composer and the fixed ones over them.
pub fn effective(composer: &Part) -> Value {
    let r = copy(&composer.at("настройки"));
    let fixed = composer.at("фиксированныенастройки");
    if let (Some(r), Some(f)) = (part_of(&r), part_of(&fixed)) {
        for low in ["отбор", "порядок", "условноеоформление", "пользовательскиеполя"] { if let (Some(to), Some(from)) = (part_of(&r.at(low)), part_of(&f.at(low))) { to.items.borrow_mut().extend(from.items.borrow().iter().map(copy)) } }
        for low in ["параметрыданных", "параметрывывода"] { if let (Some(to), Some(from)) = (part_of(&r.at(low)), part_of(&f.at(low))) { for i in from.items.borrow().iter() { if let Some(i) = part_of(i).filter(|i| i.used()) { to.set_param(&i.str("параметр"), i.at("значение")) } } } }
    }
    r
}
/// `ПараметрыДанных` of a composer has every parameter of its schema: those that the settings do not name have the value of the schema.
pub(crate) fn all_params(composer: &Part) {
    let (Some(schema), Some(set)) = (part_of(&composer.at("схема")).map(|s| s.inside("параметры")), part_of(&composer.at("настройки")).map(|s| s.at("параметрыданных"))) else { return };
    let Some(given) = part_of(&set) else { return };
    for p in schema.iter().filter_map(part_of) {
        let n = p.str("имя");
        if n.is_empty() || given.param(&n.to_lowercase()).is_some() { continue }
        let v = p.at("значение");
        let on = p.str("использование") == "Всегда" || !crate::dcs_run::empty(&v);
        given.set_param(&n, copy(&v));
        if let Some(x) = given.param(&n.to_lowercase()) { if let Some(x) = part_of(&x) { x.put("использование", Value::Bool(on && p.str("выражение").is_empty())) } }
    }
}
/// What an appearance may say, both names.
pub(crate) const LOOKS: [(&str, &str); 25] = [("ЦветФона", "BackColor"), ("ЦветТекста", "TextColor"), ("ЦветВДиаграмме", "ColorInChart"), ("ЦветГраницы", "BorderColor"), ("СтильГраницы", "BorderStyle"), ("Шрифт", "Font"), ("Отступ", "Indent"), ("АвтоОтступ", "AutoIndent"), ("ГоризонтальноеПоложение", "HorizontalAlign"), ("ВертикальноеПоложение", "VerticalAlign"), ("Размещение", "Placement"), ("ОриентацияТекста", "TextOrientation"), ("Формат", "Format"),
    ("ВыделятьОтрицательные", "MarkNegatives"), ("МинимальнаяШирина", "MinimumWidth"), ("МаксимальнаяШирина", "MaximumWidth"), ("МинимальнаяВысота", "MinimumHeight"), ("МаксимальнаяВысота", "MaximumHeight"), ("Текст", "Text"), ("Видимость", "Visible"), ("Доступность", "Enabled"), ("ТолькоПросмотр", "ReadOnly"), ("Отображать", "Show"), ("ОтметкаНезаполненного", "MarkIncomplete"), ("РасшифровкаИспользование", "DrillDownUse")];
/// A parameter of an appearance: there are all of them, those nobody has set are not in use.
fn look_of(p: &Part, low: &str) -> Option<Value> {
    if let Some(v) = p.param(low) { return Some(v) }
    let n = LOOKS.iter().find(|n| n.0.to_lowercase() == low || n.1.to_lowercase() == low)?;
    if let Some(v) = p.param(&n.0.to_lowercase()).or_else(|| p.param(&n.1.to_lowercase())) { return Some(v) }
    let v = make("ЗначениеПараметраКомпоновкиДанных", |x| { x.put("параметр", sys("ПараметрКомпоновкиДанных", n.0)); x.put("использование", Value::Bool(false)) });
    p.items.borrow_mut().push(v.clone());
    Some(v)
}
/// An output parameter: the ones nobody has set are there, not in use.
fn out_param(p: &Part, low: &str) -> Option<Value> {
    const ALL: [(&str, &str, &str); 11] = [("Заголовок", "Title", ""), ("ВыводитьЗаголовок", "TitleOutput", "ТипВыводаТекстаКомпоновкиДанных"), ("ВыводитьПараметрыДанных", "DataParametersOutput", "ТипВыводаТекстаКомпоновкиДанных"), ("ВыводитьОтбор", "FilterOutput", "ТипВыводаТекстаКомпоновкиДанных"), ("МакетОформления", "AppearanceTemplate", ""),
        ("РасположениеПолейГруппировки", "GroupFieldsPlacement", "РасположениеПолейГруппировкиКомпоновкиДанных"), ("РасположениеГруппировки", "GroupPlacement", "РасположениеГруппировкиКомпоновкиДанных"), ("РасположениеИтогов", "TotalPlacement", "РасположениеИтоговКомпоновкиДанных"), ("РасположениеОбщихИтогов", "OverallTotalPlacement", "РасположениеИтоговКомпоновкиДанных"), ("ГоризонтальноеРасположениеОбщихИтогов", "HorizontalOverallPlacement", "РасположениеИтоговКомпоновкиДанных"), ("ВертикальноеРасположениеОбщихИтогов", "VerticalOverallPlacement", "РасположениеИтоговКомпоновкиДанных")];
    if let Some(v) = p.param(low) { return Some(v) }
    let n = ALL.iter().find(|n| n.0.to_lowercase() == low || n.1.to_lowercase() == low)?;
    if let Some(v) = p.param(&n.0.to_lowercase()).or_else(|| p.param(&n.1.to_lowercase())) { return Some(v) }
    let v = make("ЗначениеПараметраКомпоновкиДанных", |x| { x.put("параметр", sys("ПараметрКомпоновкиДанных", n.0)); x.put("значение", if n.2.is_empty() { Value::str("") } else { sys(n.2, "Авто") }); x.put("использование", Value::Bool(false)) });
    p.items.borrow_mut().push(v.clone());
    Some(v)
}
/// Where an element of the settings stands under `p`, as a text: `структура/0/порядок/2`. A name and a number go in turns, so what the settings add by themselves later changes nothing.
fn way_to(p: &Part, x: &Value, me: &Value) -> Option<String> {
    fn go(p: &Part, x: &Value, way: &mut String) -> bool {
        for (n, i) in p.items.borrow().iter().enumerate() { let l = way.len(); *way += &format!("/{n}"); if i.eq(x) || part_of(i).is_some_and(|i| go(i, x, way)) { return true } way.truncate(l) }
        for n in p.props.borrow().iter().filter(|n| &*n.low != "схема") { let l = way.len(); *way += &format!("/{}", n.low); if n.value.eq(x) && part_of(x).is_some() || part_of(&n.value).is_some_and(|i| go(i, x, way)) { return true } way.truncate(l) }
        false
    }
    let mut w = String::new();
    (me.eq(x) || go(p, x, &mut w)).then_some(w)
}
fn by_way(from: &Value, way: &str) -> Option<Value> {
    let mut at = from.clone();
    for s in way.split('/').skip(1) { let next = { let p = part_of(&at)?; match s.parse::<usize>() { Ok(n) => p.items.borrow().get(n).cloned()?, Err(_) => p.at(s) } }; at = next }
    part_of(&at)?;
    Some(at)
}
impl Interp {
    pub(crate) fn new_part(&self, low: &str, a: &[Value]) -> Res<Option<Value>> {
        if matches!(low, "параметркомпоновкиданных" | "datacompositionparameter") { return Ok(Some(sys("ПараметрКомпоновкиДанных", &a.first().map_or(Ok(String::new()), |v| self.text(v))?))); }
        let Some(k) = kind(low) else { return Ok(None) };
        let v = Part::new(k);
        let Some(p) = part_of(&v) else { return Ok(None) };
        match (k, a) {
            ("ИсточникДоступныхНастроекКомпоновкиДанных", [s, ..]) => p.put("схема", s.clone()),
            ("СтандартныйПериод" | "СтандартнаяДатаНачала", [s @ Value::Sys(..), ..]) => p.put("вариант", s.clone()),
            ("СтандартныйПериод", [s, e, ..]) => { p.put("датаначала", s.clone()); p.put("датаокончания", e.clone()) }
            _ => {}
        }
        Ok(Some(v))
    }
    pub(crate) fn part_get(&self, o: &Rc<Obj>, low: &str) -> Option<Value> {
        let p = part(o)?;
        if let Some(v) = self.avail_get(p, low) { return Some(v) }
        if let Some(i) = p.slot(low) { let l = p.props.borrow()[i].low.clone(); if p.kind.starts_with("КомпоновщикН") && l.ends_with("настройки") { crate::avail::settle(&p.at(&l), &p.at("схема")) } return Some(period_get(p, &l).unwrap_or_else(|| from(o, p.at(&l)))); }
        match low {
            // the elements of a collection are in it
            "элементы" | "items" => Some(Value::Obj(o.clone())),
            // a parameter of a layout has a name where one of the settings has a parameter
            "имя" | "name" if p.slot("параметр").is_some() => Some(Value::str(&p.str("параметр"))),
            "пользовательскиенастройки" | "usersettings" if p.kind.starts_with("КомпоновщикН") => { let v = Part::new("ПользовательскиеНастройкиКомпоновкиДанных"); let mut found = vec![]; user_items(&p.at("настройки"), &mut found); if let Some(u) = part_of(&v) { *u.items.borrow_mut() = found; u.put("дополнительныесвойства", p.at("дополнительныесвойства")) } Some(v) }
            _ => p.items.borrow().iter().find(|i| part_of(i).is_some_and(|i| i.label().to_lowercase() == low)).cloned().map(|v| from(o, v)).or_else(|| matches!(low, "родитель" | "parent").then(|| parent(p))),
        }
    }
    pub(crate) fn part_set(&self, p: &Part, low: &str, v: Value) -> Res<()> {
        let i = p.slot(low).ok_or("Поле объекта не обнаружено")?;
        let l = p.props.borrow()[i].low.clone();
        // a date of its own makes the period arbitrary
        if period_get(p, &l).is_some() {
            if p.kind == "СтандартныйПериод" { for n in ["датаначала", "датаокончания"] { if let Some(d) = period_get(p, n) { p.put(n, d) } } }
            p.put("вариант", if p.kind == "СтандартныйПериод" { sys("ВариантСтандартногоПериода", "Произвольный") } else { sys("ВариантСтандартнойДатыНачала", "ПроизвольнаяДата") });
        }
        let v = match (&*l, v) { ("поле" | "левоезначение", Value::Str(s)) => sys("ПолеКомпоновкиДанных", &s), ("параметр", Value::Str(s)) => sys("ПараметрКомпоновкиДанных", &s), (_, v) => v };
        p.put(&l, v);
        Ok(())
    }
    pub(crate) fn part_call(&self, o: &Rc<Obj>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let Some(p) = part(o) else { return Ok(None) };
        let arg = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted"));
        let need = |i: usize| arg(i).ok_or("Недостаточно фактических параметров");
        let name = |v: &Value| self.text(v).map(|t| t.to_lowercase());
        if let Some(v) = self.avail_call(p, low, a)? { return Ok(Some(v)) }
        Ok(Some(match (p.kind, low) {
            ("КомпоновщикНастроекКомпоновкиДанных", _) => match low {
                "инициализировать" | "initialize" => { let s = need(0)?; let s = part_of(s).filter(|s| s.kind.starts_with("Источник")).map_or(s.clone(), |s| s.at("схема")); p.put("схема", self.schema_of(&s)); all_params(p); Value::Undefined }
                "загрузитьнастройки" | "loadsettings" => { p.put("настройки", copy(need(0)?)); all_params(p); Value::Undefined }
                "загрузитьфиксированныенастройки" | "loadfixedsettings" => { p.put("фиксированныенастройки", copy(need(0)?)); Value::Undefined }
                "загрузитьпользовательскиенастройки" | "loadusersettings" => {
                    if let Some(u) = part_of(need(0)?) { if p.slot("дополнительныесвойства").is_some() { p.put("дополнительныесвойства", u.at("дополнительныесвойства")) } }
                    // the same elements by their identifiers
                    let mut mine = vec![];
                    user_items(&p.at("настройки"), &mut mine);
                    for u in part_of(need(0)?).map(Part::list).unwrap_or_default() {
                        let Some(u) = part_of(&u) else { continue };
                        let id = u.str("идентификаторпользовательскойнастройки");
                        for m in mine.iter().filter_map(part_of).filter(|m| m.str("идентификаторпользовательскойнастройки") == id) {
                            // what is given may be these very elements
                            let v = Value::obj(Obj::Part(Box::new(Part { kind: u.kind, props: RefCell::new(u.props.borrow().clone()), items: RefCell::new(u.list()), home: u.home.clone(), up: Default::default() })));
                            let v = copy(&v);
                            if let Some(v) = part_of(&v) { let (p, i) = (v.props.borrow().clone(), v.list()); *m.props.borrow_mut() = p; *m.items.borrow_mut() = i }
                        }
                    }
                    Value::Undefined
                }
                "развернутьавтополя" | "expandautofields" => { crate::spread::spread(&p.at("схема"), &p.at("настройки")); Value::Undefined }
                "получитьнастройки" | "getsettings" => effective(p),
                "восстановить" | "refresh" | "restore" => Value::Undefined,
                _ => return Ok(None),
            },
            ("КомпоновщикМакетаКомпоновкиДанных", "выполнить" | "execute") => {
                let (s, n) = (copy(need(0)?), copy(need(1)?));
                if let Some(d) = arg(2).and_then(part_of).filter(|d| d.kind.starts_with("ДанныеРасшифровки")) { d.put("настройки", n.clone()) }
                // `ГенераторМакетаКомпоновкиДанныхДляКоллекцииЗначений`: modules take the queries of such a layout and run them themselves
                let bare = arg(4).is_some_and(|v| matches!(v, Value::Type(t) if t.contains("коллекциизначений") || t.contains("valuecollection")));
                let ready = if bare { let v = part_of(&n).map(|n| n.at("параметрыданных")); v.as_ref().and_then(part_of).and_then(|v| self.ready_sets(&s, &n, v).ok()) } else { None };
                make("МакетКомпоновкиДанных", |t| { t.put("наборыданных", ready.clone().or_else(|| part_of(&s).map(|s| s.at("наборыданных"))).unwrap_or(Value::Undefined)); t.put("значенияпараметров", part_of(&n).map_or(Value::Undefined, |n| n.at("параметрыданных"))); t.put("схема", s.clone()); t.put("настройки", n.clone()) })
            }
            ("ПроцессорКомпоновкиДанных", "инициализировать" | "initialize") => { p.put("отдан", Value::Undefined); p.put("макет", need(0)?.clone()); p.put("наборы", arg(1).cloned().unwrap_or(Value::Undefined)); Value::Undefined }
            ("ПроцессорКомпоновкиДанных", "сбросить" | "reset") => { p.put("отдан", Value::Undefined); Value::Undefined }
            // the whole result is one element here: an output processor takes it, and there is no other
            ("ПроцессорКомпоновкиДанных", "следующий" | "next") => { if matches!(p.at("отдан"), Value::Bool(true)) { return Ok(Some(Value::Undefined)) } p.put("отдан", Value::Bool(true)); make("ЭлементРезультатаКомпоновкиДанных", |x| { x.put("макет", p.at("макет")); x.put("наборы", p.at("наборы")) }) }
            ("ПроцессорВыводаРезультатаКомпоновкиДанныхВТабличныйДокумент", "установитьдокумент" | "setdocument") | ("ПроцессорВыводаРезультатаКомпоновкиДанныхВКоллекциюЗначений", "установитьобъект" | "setobject") => { p.put("приемник", need(0)?.clone()); Value::Undefined }
            ("ПроцессорВыводаРезультатаКомпоновкиДанныхВТабличныйДокумент", "начатьвывод" | "beginoutput" | "закончитьвывод" | "endoutput") | ("ПроцессорВыводаРезультатаКомпоновкиДанныхВКоллекциюЗначений", "начатьвывод" | "beginoutput" | "закончитьвывод" | "endoutput") => p.at("приемник"),
            (k, "вывести" | "output" | "вывестиэлемент" | "outputitem") if k.starts_with("ПроцессорВывода") => {
                let run = need(0)?;
                let (t, sets) = part_of(run).filter(|r| matches!(r.kind, "ПроцессорКомпоновкиДанных" | "ЭлементРезультатаКомпоновкиДанных")).map(|r| (r.at("макет"), r.at("наборы"))).ok_or("Нужен ПроцессорКомпоновкиДанных")?;
                let t = part_of(&t).ok_or("Процессор компоновки не инициализирован")?;
                let to = p.at("приемник");
                let schema = t.at("схема");
                self.changed_sets(&t.at("наборыданных"), &schema, &t.at("настройки"));
                self.extra.borrow_mut().rows = 0;
                self.compose(&schema, &t.at("настройки"), &sets, &to)?;
                // what a module asks of the result: is there anything in it
                if let Some(x) = part_of(run).filter(|_| self.extra.borrow().rows > 0) { let n = self.extra.borrow().rows as i64; let v = x.at("значенияпараметров"); if let Some(v) = part_of(&v) { v.set_param("КоличествоСтрок", Value::int(n)) } }
                to
            }
            ("ПользовательскиеНастройкиКомпоновкиДанных", "получитьосновныенастройкипоидентификаторупользовательскойнастройки" | "getmainsettingsbyusersettingid") => {
                let id = self.text(need(0)?)?;
                Value::obj(Obj::Array(RefCell::new(p.list().into_iter().filter(|i| part_of(i).is_some_and(|i| i.str("идентификаторпользовательскойнастройки") == id)).collect())))
            }
            ("ПользовательскиеНастройкиКомпоновкиДанных", "найти" | "find") => { let id = self.text(need(0)?)?; p.items.borrow().iter().find(|i| part_of(i).is_some_and(|i| i.str("идентификаторпользовательскойнастройки") == id)).cloned().unwrap_or(Value::Undefined) }
            ("ОформлениеКомпоновкиДанных", "найтизначениепараметра" | "findparametervalue" | "найти" | "find") => look_of(p, &name(need(0)?)?).unwrap_or(Value::Undefined),
            ("ОформлениеКомпоновкиДанных", "установитьзначениепараметра" | "setparametervalue") => { let n = self.text(need(0)?)?; if let Some(x) = look_of(p, &n.to_lowercase()) { if let Some(x) = part_of(&x) { x.put("значение", need(1)?.clone()); x.put("использование", Value::Bool(true)) } } else { p.set_param(&n, need(1)?.clone()) } Value::Undefined }
            ("ЗначенияПараметровВыводаКомпоновкиДанных", "найтизначениепараметра" | "findparametervalue") => out_param(p, &name(need(0)?)?).unwrap_or(Value::Undefined),
            (k, "найтизначениепараметра" | "findparametervalue") if k.starts_with("ЗначенияП") || k.starts_with("Оформление") => p.param(&name(need(0)?)?).unwrap_or(Value::Undefined),
            (k, "установитьзначениепараметра" | "setparametervalue") if k.starts_with("ЗначенияП") || k.starts_with("Оформление") => { p.set_param(&self.text(need(0)?)?, need(1)?.clone()); Value::Undefined }
            // `УстановитьВыражениеИтоговыхЗаписей(…)`, `ПолучитьВыражениеИтоговыхЗаписей()`
            ("ПользовательскоеПолеВыражениеКомпоновкиДанных", _) => match (low.strip_prefix("установить").or(low.strip_prefix("set")), low.strip_prefix("получить").or(low.strip_prefix("get"))) {
                (Some(n), _) if p.slot(n).is_some() => { self.part_set(p, n, need(0)?.clone())?; Value::Undefined }
                (_, Some(n)) if p.slot(n).is_some() => self.part_get(o, n).unwrap_or(Value::Undefined),
                _ => return Ok(None),
            },
            (_, "получитьидентификаторпообъекту" | "getidbyobject") => way_to(p, need(0)?, &Value::Obj(o.clone())).map_or(Value::Undefined, |w| sys("ИдентификаторКомпоновкиДанных", &w)),
            (_, "получитьобъектпоидентификатору" | "getobjectbyid") => match need(0)? { Value::Sys(k, w) if &**k == "ИдентификаторКомпоновкиДанных" => by_way(&Value::Obj(o.clone()), w).unwrap_or(Value::Undefined), _ => Value::Undefined },
            (k, low) if spec(&k.to_lowercase()).is_some_and(|s| !s.2.is_empty()) || k == "ПользовательскиеНастройкиКомпоновкиДанных" && !matches!(low, "добавить" | "add" | "вставить" | "insert") => match low {
                "добавить" | "add" | "вставить" | "insert" => {
                    let at = if matches!(low, "вставить" | "insert") { Some(idx(need(0)?)?) } else { None };
                    let t = arg(at.is_some() as usize);
                    let v = match t { Some(Value::Type(t)) => Part::new(kind(t).ok_or("Такой элемент сюда не добавить")?), Some(v @ Value::Obj(_)) => copy(v), _ => Part::new(spec(&k.to_lowercase()).map_or("", |s| s.2)) };
                    let mut i = p.items.borrow_mut();
                    // the path of a user field is given by the platform
                    if let Some(f) = part_of(&v).filter(|f| p.kind == "ПользовательскиеПоляКомпоновкиДанных" && f.str("путькданным").is_empty()) {
                        let free = (1..).map(|n| format!("ПользовательскиеПоля.Поле{n}")).find(|n| !i.iter().filter_map(part_of).any(|x| x.str("путькданным") == *n)).unwrap_or_default();
                        f.put("путькданным", Value::str(&free));
                    }
                    let n = i.len();
                    i.insert(at.unwrap_or(n).min(n), v.clone());
                    from(o, v)
                }
                "удалить" | "delete" => { let v = need(0)?; let k = match v { Value::Num(_) => idx(v)?, v => p.items.borrow().iter().position(|i| i.eq(v)).ok_or("Элемент не найден")? }; if k >= p.items.borrow().len() { return Err("Индекс за границами".into()) } p.items.borrow_mut().remove(k); Value::Undefined }
                "очистить" | "clear" => { p.items.borrow_mut().clear(); Value::Undefined }
                "количество" | "count" => Value::int(p.items.borrow().len() as i64),
                "получить" | "get" => from(o, p.items.borrow().get(idx(need(0)?)?).cloned().ok_or("Индекс за границами")?),
                "индекс" | "indexof" => { let v = need(0)?; Value::int(p.items.borrow().iter().position(|i| i.eq(v)).map_or(-1, |i| i as i64)) }
                "найти" | "find" => { let n = name(need(0)?)?; if k == "ЗначенияПараметровВыводаКомпоновкиДанных" { if let Some(v) = out_param(p, &n) { return Ok(Some(v)) } } self.part_get(o, &n).unwrap_or(Value::Undefined) }
                _ => return Ok(None),
            },
            _ => return Ok(None),
        }))
    }

    // ---- reports
    /// The schema a report has, when it has one.
    pub fn report_schema(&self, meta: usize) -> Res<Option<Value>> {
        let m = self.meta(meta);
        if m.kind != crate::meta::Kind::Report { return Ok(None) }
        let p = m.dir.with_extension("xml");
        let name = { let t = crate::meta::read(&p)?; let d = crate::meta::parse(&p, &t)?; d.descendants().find(|n| n.tag_name().name() == "MainDataCompositionSchema").and_then(|n| n.text()).unwrap_or("").trim().rsplit('.').next().unwrap_or("").to_string() };
        if name.is_empty() { return Ok(None) }
        self.template(Some(meta), &name).map(Some)
    }
    /// Names of the variants of a report, their titles and settings.
    pub fn report_variants(&self, meta: usize) -> Res<Vec<(String, String, Value)>> {
        let s = self.report_schema(meta)?;
        Ok(s.as_ref().and_then(part_of).map(|s| s.inside("вариантынастроек")).unwrap_or_default().iter().filter_map(part_of).map(|v| (v.str("имя"), v.str("представление"), v.at("настройки"))).collect())
    }
    /// Makes a report by the settings of a variant as they are.
    pub fn compose_variant(&self, meta: usize, settings: &Value) -> Res {
        let to = self.create("табличныйдокумент", &[])?;
        let o = self.new_data(meta, None)?;
        let Obj::Data(d) = &*o else { return Ok(to) };
        let c = self.report_prop(d, "компоновщикнастроек")?.ok_or("У отчёта нет схемы компоновки данных")?;
        if let Some(c) = part_of(&c) { c.put("настройки", copy(settings)); all_params(c) }
        self.compose_report(&o, &to)?;
        Ok(to)
    }
    /// `СхемаКомпоновкиДанных` and `КомпоновщикНастроек` of a report object: made when they are asked for.
    pub(crate) fn report_prop(&self, d: &crate::objects::Data, low: &str) -> Res<Option<Value>> {
        let low = match low { "схемакомпоновкиданных" | "datacompositionschema" => "схемакомпоновкиданных", "компоновщикнастроек" | "settingscomposer" => "компоновщикнастроек", _ => return Ok(None) };
        if let Some(v) = d.vars.borrow().get(low) { return Ok(Some(v.clone())) }
        let Some(s) = self.report_schema(d.meta)? else { return Ok(None) };
        let c = make("КомпоновщикНастроекКомпоновкиДанных", |c| { c.put("схема", s.clone()); if let Some(s) = part_of(&s) { c.put("настройки", copy(&s.at("настройкипоумолчанию"))) } all_params(c) });
        d.vars.borrow_mut().insert("схемакомпоновкиданных".into(), s);
        d.vars.borrow_mut().insert("компоновщикнастроек".into(), c);
        Ok(d.vars.borrow().get(low).cloned())
    }
    /// `СкомпоноватьРезультат`: the handler of the module, then the standard way.
    pub fn compose_report(&self, o: &Rc<Obj>, sheet: &Value) -> Res<()> {
        let Obj::Data(d) = &**o else { return Err("Нужен объект отчёта".into()) };
        let mut a = vec![sheet.clone(), Part::new("ДанныеРасшифровкиКомпоновкиДанных"), Value::Bool(true), Value::Undefined];
        self.event(o, d.meta, "прикомпоновкерезультата", &mut a)?;
        if !truth(&a[2])? { return Ok(()) }
        let c = self.report_prop(d, "компоновщикнастроек")?.ok_or("У отчёта нет схемы компоновки данных")?;
        let s = self.report_prop(d, "схемакомпоновкиданных")?.unwrap_or(Value::Undefined);
        if let Value::Obj(x) = sheet { if let Some(x) = crate::sheet::sheet(x) { x.clear() } }
        self.compose(&s, &effective(part_of(&c).ok_or("Нужен компоновщик настроек")?), &Value::Undefined, sheet)
    }
}
/// The date of a `СтандартнаяДатаНачала` where a date is asked for.
pub(crate) fn start_date(v: &Value) -> Option<i64> { let p = part_of(v).filter(|p| p.kind == "СтандартнаяДатаНачала")?; Some(beginning(&p.str("вариант"), value::now()).unwrap_or(if let Value::Date(d) = p.at("дата") { d } else { 0 })) }
