//! Whatever a file of the configuration says about an object, as properties of `Метаданные.X.Y`. Nothing is read before somebody asks.
//! Names of properties and of their values are those of the public documentation as remembered; a property that is in the file is always given.
use crate::text::Text;
use crate::builtins::props;
use crate::interp::{Interp, Res};
use crate::meta::{Kind, N, Ty, child};
use crate::metadata::{value, OTHERS, PARTS};
use crate::objects::Obj;
use crate::value::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::OnceLock;

/// So many files are kept in memory; one more, and all of them are forgotten.
const FILES: usize = 400;
/// An element of a file. `name`: its attribute `name` or `from`; `ty`: that of the value.
pub(crate) struct El { tag: String, name: String, ty: String, text: String, kids: Vec<El>, /** Of the main language. */ title: Option<String>, types: Option<Ty> }
/// Files that were asked about, and names in folders.
#[derive(Default)]
pub(crate) struct Cache { files: RefCell<HashMap<PathBuf, Option<Rc<El>>>>, dirs: RefCell<HashMap<PathBuf, Rc<Vec<String>>>>, /** What was answered: a full name, a property. The description does not change while a session lasts. */ pub(crate) said: RefCell<Said>, /** Full names as modules and files write them. */ pub(crate) named: RefCell<crate::fast::Map<Box<str>, Option<Text>>> }
type Said = crate::fast::Map<Box<str>, crate::fast::Map<Box<str>, Option<Value>>>;
/// The Russian name of a property of a file: `CodeLength` gives `ДлинаКода`.
pub(crate) fn told(tag: &str) -> Option<&'static str> { SCHEMA.iter().flat_map(|s| s.1.split_whitespace()).filter_map(|w| w.split_once('|')).find(|w| w.1 == tag).map(|w| w.0) }
impl Cache { /** An external report or processor came: what was answered before may be wrong. */ pub(crate) fn forget(&self) { self.files.borrow_mut().clear(); self.dirs.borrow_mut().clear(); self.said.borrow_mut().clear(); self.named.borrow_mut().clear(); } }

/// Tags of files and properties their objects have even when the file is silent: older ones do not know all of them.
const SCHEMA: &[(&str, &str)] = &[
    ("*", "Имя|Name Синоним|Synonym Комментарий|Comment ПринадлежностьОбъекта|ObjectBelonging"),
    ("Catalog Document Enum ChartOfCharacteristicTypes ExchangePlan BusinessProcess Task ChartOfAccounts ChartOfCalculationTypes", "ВводПоСтроке|InputByString ОсновнаяФормаСписка|DefaultListForm ОсновнаяФормаДляВыбора|DefaultChoiceForm ДополнительнаяФормаСписка|AuxiliaryListForm ДополнительнаяФормаДляВыбора|AuxiliaryChoiceForm БыстрыйВыбор|QuickChoice \
        ПредставлениеСписка|ListPresentation РасширенноеПредставлениеСписка|ExtendedListPresentation Пояснение|Explanation СпособВыбора|ChoiceMode Характеристики|Characteristics ИспользоватьСтандартныеКоманды|UseStandardCommands ИсторияВыбораПриВводе|ChoiceHistoryOnInput СпособПоискаСтрокиПриВводеПоСтроке|SearchStringModeOnInputByString \
        ПолнотекстовыйПоискПриВводеПоСтроке|FullTextSearchOnInputByString РежимПолученияДанныхВыбораПриВводеПоСтроке|ChoiceDataGetModeOnInputByString"),
    ("Catalog Document ChartOfCharacteristicTypes ExchangePlan BusinessProcess Task ChartOfAccounts ChartOfCalculationTypes", "ПредставлениеОбъекта|ObjectPresentation РасширенноеПредставлениеОбъекта|ExtendedObjectPresentation ОсновнаяФормаОбъекта|DefaultObjectForm ДополнительнаяФормаОбъекта|AuxiliaryObjectForm ВводитсяНаОсновании|BasedOn \
        ПоляБлокировкиДанных|DataLockFields РежимУправленияБлокировкойДанных|DataLockControlMode ПолнотекстовыйПоиск|FullTextSearch СозданиеПриВводе|CreateOnInput ИсторияДанных|DataHistory ОбновлениеИсторииДанныхСразуПослеЗаписи|UpdateDataHistoryImmediatelyAfterWrite \
        ВыполнятьОбработкуПослеЗаписиВерсииИсторииДанных|ExecuteAfterWriteDataHistoryVersionProcessing ВключатьСправкуВСодержание|IncludeHelpInContents"),
    ("Catalog ChartOfCharacteristicTypes ExchangePlan ChartOfAccounts ChartOfCalculationTypes", "ДлинаКода|CodeLength ДлинаНаименования|DescriptionLength ДопустимаяДлинаКода|CodeAllowedLength ОсновноеПредставление|DefaultPresentation СпособРедактирования|EditType"),
    ("Catalog ChartOfCharacteristicTypes", "Иерархический|Hierarchical ГруппыСверху|FoldersOnTop Автонумерация|Autonumbering ОсновнаяФормаГруппы|DefaultFolderForm ОсновнаяФормаДляВыбораГруппы|DefaultFolderChoiceForm ДополнительнаяФормаГруппы|AuxiliaryFolderForm ДополнительнаяФормаДляВыбораГруппы|AuxiliaryFolderChoiceForm"),
    ("Catalog ChartOfCharacteristicTypes ChartOfAccounts", "СерииКодов|CodeSeries КонтрольУникальности|CheckUnique"),
    ("Catalog ChartOfCharacteristicTypes ChartOfAccounts ChartOfCalculationTypes", "ОбновлениеПредопределенныхДанных|PredefinedDataUpdate"),
    ("Catalog", "ВидИерархии|HierarchyType ОграничиватьКоличествоУровней|LimitLevelCount КоличествоУровней|LevelCount Владельцы|Owners ИспользованиеПодчинения|SubordinationUse ТипКода|CodeType"),
    ("ChartOfCalculationTypes", "ТипКода|CodeType"),
    ("Document BusinessProcess Task", "ТипНомера|NumberType ДлинаНомера|NumberLength ДопустимаяДлинаНомера|NumberAllowedLength КонтрольУникальности|CheckUnique Автонумерация|Autonumbering"),
    ("Document BusinessProcess DocumentNumerator", "ТипНомера|NumberType ДлинаНомера|NumberLength ДопустимаяДлинаНомера|NumberAllowedLength КонтрольУникальности|CheckUnique ПериодичностьНомера|NumberPeriodicity"),
    ("Document", "Нумератор|Numerator Проведение|Posting ОперативноеПроведение|RealTimePosting УдалениеДвижений|RegisterRecordsDeletion ЗаписьДвиженийПриПроведении|RegisterRecordsWritingOnPost ЗаполнениеПоследовательностей|SequenceFilling Движения|RegisterRecords ПривилегированныйРежимПриПроведении|PostInPrivilegedMode ПривилегированныйРежимПриОтменеПроведения|UnpostInPrivilegedMode"),
    ("ChartOfCharacteristicTypes", "Тип|Type ДополнительныеЗначенияХарактеристик|CharacteristicExtValues"),
    ("ChartOfAccounts", "ВидыСубконто|ExtDimensionTypes МаксКоличествоСубконто|MaxExtDimensionCount МаскаКода|CodeMask АвтоПорядокПоКоду|AutoOrderByCode ДлинаПорядка|OrderLength"),
    ("ChartOfCalculationTypes", "ЗависимостьОтВидовРасчета|DependenceOnCalculationTypes БазовыеПланыВидовРасчета|BaseCalculationTypes ИспользуетПериодДействия|ActionPeriodUse"),
    ("ExchangePlan", "РаспределеннаяИнформационнаяБаза|DistributedInfoBase ВключатьРасширенияКонфигурации|IncludeConfigurationExtensions Состав|Content"),
    ("BusinessProcess", "Задача|Task СозданиеЗадачВПривилегированномРежиме|CreateTaskInPrivilegedMode"),
    ("Task", "ОсновноеПредставление|DefaultPresentation ДлинаНаименования|DescriptionLength АвтоПрефиксНомераЗадачи|TaskNumberAutoPrefix Адресация|Addressing ОсновнойРеквизитАдресации|MainAddressingAttribute ТекущийИсполнитель|CurrentPerformer СпособРедактирования|EditType"),
    ("InformationRegister AccumulationRegister AccountingRegister CalculationRegister", "ИспользоватьСтандартныеКоманды|UseStandardCommands ВключатьСправкуВСодержание|IncludeHelpInContents ОсновнаяФормаСписка|DefaultListForm ДополнительнаяФормаСписка|AuxiliaryListForm РежимУправленияБлокировкойДанных|DataLockControlMode ПолнотекстовыйПоиск|FullTextSearch \
        ПредставлениеСписка|ListPresentation РасширенноеПредставлениеСписка|ExtendedListPresentation Пояснение|Explanation"),
    ("InformationRegister", "ПериодичностьРегистраСведений|InformationRegisterPeriodicity РежимЗаписи|WriteMode ОсновнойОтборПоПериоду|MainFilterOnPeriod РазрешитьИтогиСрезПервых|EnableTotalsSliceFirst РазрешитьИтогиСрезПоследних|EnableTotalsSliceLast ПредставлениеЗаписи|RecordPresentation РасширенноеПредставлениеЗаписи|ExtendedRecordPresentation \
        ОсновнаяФормаЗаписи|DefaultRecordForm ДополнительнаяФормаЗаписи|AuxiliaryRecordForm СпособРедактирования|EditType ИсторияДанных|DataHistory ОбновлениеИсторииДанныхСразуПослеЗаписи|UpdateDataHistoryImmediatelyAfterWrite ВыполнятьОбработкуПослеЗаписиВерсииИсторииДанных|ExecuteAfterWriteDataHistoryVersionProcessing"),
    ("AccumulationRegister", "ВидРегистра|RegisterType РазрешитьРазделениеИтогов|EnableTotalsSplitting"),
    ("AccountingRegister", "ПланСчетов|ChartOfAccounts Корреспонденция|Correspondence ДлинаПериодаКорректировки|PeriodAdjustmentLength РазрешитьРазделениеИтогов|EnableTotalsSplitting"),
    ("CalculationRegister", "Периодичность|Periodicity ПериодДействия|ActionPeriod БазовыйПериод|BasePeriod График|Schedule ЗначениеГрафика|ScheduleValue ДатаГрафика|ScheduleDate ПланВидовРасчета|ChartOfCalculationTypes"),
    ("Constant", "Тип|Type ИспользоватьСтандартныеКоманды|UseStandardCommands ОсновнаяФорма|DefaultForm РасширенноеПредставление|ExtendedPresentation Пояснение|Explanation РежимУправленияБлокировкойДанных|DataLockControlMode ИсторияДанных|DataHistory"),
    ("Report DataProcessor", "ИспользоватьСтандартныеКоманды|UseStandardCommands ОсновнаяФорма|DefaultForm ДополнительнаяФорма|AuxiliaryForm ВключатьСправкуВСодержание|IncludeHelpInContents РасширенноеПредставление|ExtendedPresentation Пояснение|Explanation"),
    ("Report", "ОсновнаяСхемаКомпоновкиДанных|MainDataCompositionSchema ОсновнаяФормаНастроек|DefaultSettingsForm ДополнительнаяФормаНастроек|AuxiliarySettingsForm ОсновнаяФормаВарианта|DefaultVariantForm ХранилищеВариантов|VariantsStorage ХранилищеНастроек|SettingsStorage"),
    ("DocumentJournal", "РегистрируемыеДокументы|RegisteredDocuments ОсновнаяФорма|DefaultForm ДополнительнаяФорма|AuxiliaryForm ИспользоватьСтандартныеКоманды|UseStandardCommands ПредставлениеСписка|ListPresentation РасширенноеПредставлениеСписка|ExtendedListPresentation Пояснение|Explanation ВключатьСправкуВСодержание|IncludeHelpInContents"),
    ("Sequence", "ПеремещениеГраницыПриПроведении|MoveBoundaryOnPosting Документы|Documents Движения|RegisterRecords РежимУправленияБлокировкойДанных|DataLockControlMode"),
    ("Attribute Dimension Resource StandardAttribute AddressingAttribute AccountingFlag ExtDimensionAccountingFlag SessionParameter CommonAttribute Constant", "Тип|Type РежимПароля|PasswordMode Формат|Format ФорматРедактирования|EditFormat Подсказка|ToolTip ВыделятьОтрицательные|MarkNegatives Маска|Mask МногострочныйРежим|MultiLine РасширенноеРедактирование|ExtendedEdit \
        МинимальноеЗначение|MinValue МаксимальноеЗначение|MaxValue ЗаполнятьИзДанныхЗаполнения|FillFromFillingValue ЗначениеЗаполнения|FillValue ПроверкаЗаполнения|FillChecking ВыборГруппИЭлементов|ChoiceFoldersAndItems СвязиПараметровВыбора|ChoiceParameterLinks ПараметрыВыбора|ChoiceParameters БыстрыйВыбор|QuickChoice \
        СозданиеПриВводе|CreateOnInput ФормаВыбора|ChoiceForm СвязьПоТипу|LinkByType ИсторияВыбораПриВводе|ChoiceHistoryOnInput Индексирование|Indexing ПолнотекстовыйПоиск|FullTextSearch ИсторияДанных|DataHistory РежимПриведенияТипа|TypeReductionMode Использование|Use"),
    ("Dimension", "Ведущее|Master ОсновнойОтбор|MainFilter ЗапрещатьНезаполненныеЗначения|DenyIncompleteValues ИспользованиеВИтогах|UseInTotals Балансовый|Balance ПризнакУчета|AccountingFlag БазовоеИзмерение|BaseDimension СвязьСГрафиком|ScheduleLink"),
    ("Resource", "Балансовый|Balance ПризнакУчета|AccountingFlag ПризнакУчетаСубконто|ExtDimensionAccountingFlag"),
    ("AddressingAttribute", "ИзмерениеАдресации|AddressingDimension"),
    ("Column", "Ссылки|References Индексирование|Indexing"),
    ("TabularSection StandardTabularSection", "Подсказка|ToolTip ПроверкаЗаполнения|FillChecking Использование|Use ДлинаНомераСтроки|LineNumberLength"),
    ("Command CommonCommand", "Группа|Group ТипПараметраКоманды|CommandParameterType РежимИспользованияПараметра|ParameterUseMode ИзменяетДанные|ModifiesData Отображение|Representation Подсказка|ToolTip Картинка|Picture СочетаниеКлавиш|Shortcut ВключатьСправкуВСодержание|IncludeHelpInContents"),
    ("CommonModule", "Глобальный|Global КлиентУправляемоеПриложение|ClientManagedApplication Сервер|Server ВнешнееСоединение|ExternalConnection КлиентОбычноеПриложение|ClientOrdinaryApplication Клиент|Client ВызовСервера|ServerCall Привилегированный|Privileged ПовторноеИспользованиеВозвращаемыхЗначений|ReturnValuesReuse"),
    ("Form CommonForm", "ТипФормы|FormType ВключатьСправкуВСодержание|IncludeHelpInContents НазначенияИспользования|UsePurposes ИспользоватьСтандартныеКоманды|UseStandardCommands РасширенноеПредставление|ExtendedPresentation Пояснение|Explanation"),
    ("Template CommonTemplate", "ТипМакета|TemplateType"),
    ("Subsystem", "ВключатьСправкуВСодержание|IncludeHelpInContents ВключатьВКомандныйИнтерфейс|IncludeInCommandInterface ИспользоватьОднуКоманду|UseOneCommand Пояснение|Explanation Картинка|Picture Состав|Content"),
    ("CommonAttribute", "Состав|Content АвтоИспользование|AutoUse РазделениеДанных|DataSeparation ИспользованиеРазделяемыхДанных|SeparatedDataUse ЗначениеРазделителяДанных|DataSeparationValue ИспользованиеРазделенияДанных|DataSeparationUse УсловноеРазделение|ConditionalSeparation РазделениеПользователей|UsersSeparation РазделениеАутентификации|AuthenticationSeparation РазделениеРасширенийКонфигурации|ConfigurationExtensionsSeparation"),
    ("FunctionalOption", "Хранение|Location ПривилегированныйРежимПриПолучении|PrivilegedGetMode Состав|Content"),
    ("FunctionalOptionsParameter", "Использование|Use"),
    ("DefinedType", "Тип|Type"),
    ("EventSubscription", "Источник|Source Событие|Event Обработчик|Handler"),
    ("CommandGroup", "Категория|Category Отображение|Representation Подсказка|ToolTip Картинка|Picture"),
    ("XDTOPackage", "ПространствоИмен|Namespace"),
    ("WebService", "ПространствоИмен|Namespace ПакетыXDTO|XDTOPackages ИмяФайлаПубликации|DescriptorFileName ПовторноеИспользованиеСеансов|ReuseSessions ВремяЖизниСеанса|SessionMaxAge"),
    ("Operation", "ТипВозвращаемогоЗначенияXDTO|XDTOReturningValueType ВозможноПустоеЗначение|Nillable ВТранзакции|Transactioned ИмяПроцедуры|ProcedureName РежимУправленияБлокировкойДанных|DataLockControlMode"),
    ("Parameter", "ТипЗначенияXDTO|XDTOValueType ВозможноПустоеЗначение|Nillable НаправлениеПередачи|TransferDirection"),
    ("HTTPService", "КорневойURL|RootURL ПовторноеИспользованиеСеансов|ReuseSessions ВремяЖизниСеанса|SessionMaxAge"),
    ("IntegrationService", "АдресВнешнегоСервисаИнтеграции|ExternalIntegrationServiceAddress"), ("IntegrationServiceChannel", "ИмяКаналаВнешнегоСервисаИнтеграции|ExternalIntegrationServiceChannelName НаправлениеСообщения|MessageDirection ОбработкаПолученияСообщения|ReceiveMessageProcessing"),
    ("URLTemplate", "Шаблон|Template"), ("Method", "HTTPМетод|HTTPMethod Обработчик|Handler"),
    ("WSReference", "URLОпределения|LocationURL"), ("Language", "КодЯзыка|LanguageCode"), ("StyleItem", "Вид|Type Значение|Value"),
    ("FilterCriterion", "Тип|Type Состав|Content ОсновнаяФорма|DefaultForm ДополнительнаяФорма|AuxiliaryForm ИспользоватьСтандартныеКоманды|UseStandardCommands ПредставлениеСписка|ListPresentation РасширенноеПредставлениеСписка|ExtendedListPresentation Пояснение|Explanation"),
    ("SettingsStorage", "ОсновнаяФормаСохранения|DefaultSaveForm ОсновнаяФормаЗагрузки|DefaultLoadForm ДополнительнаяФормаСохранения|AuxiliarySaveForm ДополнительнаяФормаЗагрузки|AuxiliaryLoadForm"),
    ("Configuration", "Версия|Version РежимОсновногоОкнаКлиентскогоПриложения|MainClientApplicationWindowMode Поставщик|Vendor ОсновнойЯзык|DefaultLanguage РежимСовместимости|CompatibilityMode РежимСовместимостиРасширенияКонфигурации|ConfigurationExtensionCompatibilityMode ОсновнойРежимЗапуска|DefaultRunMode ВариантВстроенногоЯзыка|ScriptVariant ОсновныеРоли|DefaultRoles АдресКаталогаОбновлений|UpdateCatalogAddress \
        КраткаяИнформация|BriefInformation ПодробнаяИнформация|DetailedInformation АвторскиеПрава|Copyright АдресИнформацииОПоставщике|VendorInformationAddress АдресИнформацииОКонфигурации|ConfigurationInformationAddress РежимУправленияБлокировкойДанных|DataLockControlMode РежимАвтонумерацииОбъектов|ObjectAutonumerationMode РежимИспользованияМодальности|ModalityUseMode \
        РежимИспользованияСинхронныхВызововРасширенийПлатформыИВнешнихКомпонент|SynchronousPlatformExtensionAndAddInCallUseMode РежимСовместимостиИнтерфейса|InterfaceCompatibilityMode ПрефиксИмен|NamePrefix НазначенияИспользования|UsePurposes ОсновнойИнтерфейс|DefaultInterface ОсновнойСтиль|DefaultStyle ВключатьСправкуВСодержание|IncludeHelpInContents \
        ИспользоватьУправляемыеФормыВОбычномПриложении|UseManagedFormInOrdinaryApplication ИспользоватьОбычныеФормыВУправляемомПриложении|UseOrdinaryFormInManagedApplication ДополнительныеСловариПолнотекстовогоПоиска|AdditionalFullTextSearchDictionaries ХранилищеОбщихНастроек|CommonSettingsStorage ХранилищеПользовательскихНастроекОтчетов|ReportsUserSettingsStorage \
        ХранилищеВариантовОтчетов|ReportsVariantsStorage ХранилищеНастроекДанныхФорм|FormDataSettingsStorage ХранилищеПользовательскихНастроекДинамическихСписков|DynamicListsUserSettingsStorage ОсновнаяФормаОтчета|DefaultReportForm ОсновнаяФормаВариантаОтчета|DefaultReportVariantForm ОсновнаяФормаНастроекОтчета|DefaultReportSettingsForm \
        ОсновнаяФормаНастроекДинамическогоСписка|DefaultDynamicListSettingsForm ОсновнаяФормаПоиска|DefaultSearchForm ОсновнаяФормаКонстант|DefaultConstantsForm"),
];
/// Collections of parts and tags of the objects that have them.
const HAS: &[(&str, &str)] = &[
    ("Command", "Catalog Document Enum ChartOfCharacteristicTypes ExchangePlan BusinessProcess Task ChartOfAccounts ChartOfCalculationTypes InformationRegister AccumulationRegister AccountingRegister CalculationRegister Report DataProcessor DocumentJournal FilterCriterion"),
    ("Column", "DocumentJournal"), ("AddressingAttribute", "Task"), ("AccountingFlag", "ChartOfAccounts"), ("ExtDimensionAccountingFlag", "ChartOfAccounts"),
    ("Operation", "WebService"), ("Parameter", "Operation"), ("URLTemplate", "HTTPService"), ("IntegrationServiceChannel", "IntegrationService"), ("Method", "URLTemplate"), ("Subsystem", "Subsystem"), ("Form", "FilterCriterion SettingsStorage"), ("Template", "SettingsStorage"),
];
const USING: &[&str] = &["НеИспользовать|DontUse", "Использовать|Use"];
/// Tags of properties, names of the enumeration under `Метаданные.СвойстваОбъектов`, its values; the first one is meant when the file is silent.
const VALUES: &[(&str, &str, &[&str])] = &[
    ("HierarchyType", "ВидИерархии|HierarchyType", &["ИерархияГруппИЭлементов|HierarchyFoldersAndItems", "ИерархияЭлементов|HierarchyOfItems"]),
    ("SubordinationUse", "ИспользованиеПодчинения|SubordinationUse", &["Элементам|ToItems", "Группам|ToFolders", "ГруппамИЭлементам|ToFoldersAndItems"]),
    ("CodeType", "ТипКодаСправочника|CatalogCodeType ТипКодаПланаВидовРасчета|ChartOfCalculationTypesCodeType", &["Строка|String", "Число|Number"]),
    ("CodeAllowedLength NumberAllowedLength", "ДопустимаяДлина|AllowedLength", &["Переменная|Variable", "Фиксированная|Fixed"]),
    ("CodeSeries", "СерииКодовСправочника|CatalogCodesSeries СерииКодовПланаВидовХарактеристик|ChartOfCharacteristicTypesCodesSeries СерииКодовПланаСчетов|ChartOfAccountsCodeSeries", &["ВоВсемСправочнике|WholeCatalog", "ВПределахПодчинения|WithinSubordination", "ВПределахПодчиненияВладельцу|WithinOwnerSubordination", "ВоВсемПланеВидовХарактеристик|WholeCharacteristicKind", "ВоВсемПланеСчетов|WholeChartOfAccounts"]),
    ("DefaultPresentation", "ОсновноеПредставлениеСправочника|CatalogMainPresentation ОсновноеПредставлениеПланаВидовХарактеристик|ChartOfCharacteristicTypesMainPresentation ОсновноеПредставлениеСчета|AccountMainPresentation ОсновноеПредставлениеПланаОбмена|ExchangePlanMainPresentation ОсновноеПредставлениеВидаРасчета|CalculationTypeMainPresentation ОсновноеПредставлениеЗадачи|TaskMainPresentation", &["ВВидеНаименования|AsDescription", "ВВидеКода|AsCode", "ВВидеНомера|AsNumber"]),
    ("PredefinedDataUpdate", "ОбновлениеПредопределенныхДанных|PredefinedDataUpdate", &["Авто|Auto", "ОбновлятьАвтоматически|AutoUpdate", "НеОбновлятьАвтоматически|DontAutoUpdate"]),
    ("EditType", "СпособРедактирования|EditType", &["ВДиалоге|InDialog", "ВСписке|InList", "ОбоимиСпособами|BothWays"]),
    ("ChoiceMode", "СпособВыбора|ChoiceMode", &["ОбоимиСпособами|BothWays", "БыстрыйВыбор|QuickChoice", "ИзФормы|FromForm"]),
    ("QuickChoice", "ИспользованиеБыстрогоВыбора|UseQuickChoice", &["Авто|Auto", "Использовать|Use", "НеИспользовать|DontUse"]),
    ("SearchStringModeOnInputByString", "СпособПоискаСтрокиПриВводеПоСтроке|SearchStringModeOnInputByString", &["Начало|Begin", "ЛюбаяЧасть|AnyPart"]),
    ("FullTextSearchOnInputByString", "ПолнотекстовыйПоискПриВводеПоСтроке|FullTextSearchOnInputByString", USING),
    ("ChoiceDataGetModeOnInputByString", "РежимПолученияДанныхВыбораПриВводеПоСтроке|ChoiceDataGetModeOnInputByString", &["Непосредственно|Directly", "Фоновый|Background"]),
    ("FullTextSearch", "ИспользованиеПолнотекстовогоПоиска|FullTextSearchUsing", &["Использовать|Use", "НеИспользовать|DontUse"]),
    ("CreateOnInput", "СозданиеПриВводе|CreateOnInput", &["Авто|Auto", "Использовать|Use", "НеИспользовать|DontUse"]),
    ("ChoiceHistoryOnInput", "ИсторияВыбораПриВводе|ChoiceHistoryOnInput", &["Авто|Auto", "НеИспользовать|DontUse"]),
    ("DataHistory", "ИспользованиеИсторииДанных|DataHistoryUse", USING),
    ("DataLockControlMode", "РежимУправленияБлокировкойДанных|DataLockControlMode", &["Автоматический|Automatic", "Управляемый|Managed"]),
    // that of the configuration
    ("Configuration.DataLockControlMode", "РежимУправленияБлокировкойДанныхПоУмолчанию|DefaultDataLockControlMode", &["Автоматический|Automatic", "Управляемый|Managed", "АвтоматическийИУправляемый|AutomaticAndManaged"]),
    ("NumberType", "ТипНомераДокумента|DocumentNumberType ТипНомераБизнесПроцесса|BusinessProcessNumberType ТипНомераЗадачи|TaskNumberType", &["Строка|String", "Число|Number"]),
    ("NumberPeriodicity", "ПериодичностьНомераДокумента|DocumentNumberPeriodicity ПериодичностьНомераБизнесПроцесса|BusinessProcessNumberPeriodicity", &["Непериодический|Nonperiodical", "ВПределахГода|Year", "ВПределахКвартала|Quarter", "ВПределахМесяца|Month", "ВПределахДня|Day"]),
    ("Posting", "Проведение|Posting", &["Разрешить|Allow", "Запретить|Deny"]), ("RealTimePosting", "ОперативноеПроведение|RealTimePosting", &["Разрешить|Allow", "Запретить|Deny"]),
    ("RegisterRecordsDeletion", "УдалениеДвижений|RegisterRecordsDeletion", &["УдалятьАвтоматическиПриОтменеПроведения|AutoDeleteOnUnpost", "УдалятьАвтоматически|AutoDelete", "НеУдалятьАвтоматически|AutoDeleteOff"]),
    ("RegisterRecordsWritingOnPost", "ЗаписьДвиженийПриПроведении|RegisterRecordsWritingOnPost", &["ЗаписыватьВыбранные|WriteSelected", "ЗаписыватьМодифицированные|WriteModified"]),
    ("SequenceFilling", "ЗаполнениеПоследовательностей|SequenceFilling", &["ЗаполнятьАвтоматически|AutoFill", "НеЗаполнятьАвтоматически|AutoFillOff"]),
    ("MoveBoundaryOnPosting", "ПеремещениеГраницыПоследовательностиПриПроведении|MoveBoundaryOnPosting", &["Перемещать|Move", "НеПеремещать|DontMove"]),
    ("FillChecking", "ПроверкаЗаполнения|FillChecking", &["НеПроверять|DontCheck", "ВыдаватьОшибку|ShowError"]),
    ("ChoiceFoldersAndItems", "ИспользованиеГруппИЭлементов|FoldersAndItemsUse", &["Элементы|Items", "Группы|Folders", "ГруппыИЭлементы|FoldersAndItems"]),
    ("Use", "ИспользованиеРеквизита|AttributeUse", &["ДляЭлемента|ForItem", "ДляГруппы|ForFolder", "ДляГруппыИЭлемента|ForFolderAndItem"]),
    ("Indexing", "Индексирование|Indexing", &["НеИндексировать|DontIndex", "Индексировать|Index", "ИндексироватьСДопУпорядочиванием|IndexWithAdditionalOrder"]),
    ("TypeReductionMode", "РежимПриведенияТипа|TypeReductionMode", &["ПреобразовыватьЗначения|TransformValues", "Запретить|Deny"]),
    ("InformationRegisterPeriodicity", "ПериодичностьРегистраСведений|InformationRegisterPeriodicity", &["Непериодический|Nonperiodical", "Секунда|Second", "День|Day", "Месяц|Month", "Квартал|Quarter", "Год|Year", "ПозицияРегистратора|RecorderPosition"]),
    ("Periodicity", "ПериодичностьРегистраРасчета|CalculationRegisterPeriodicity", &["Месяц|Month", "День|Day", "Квартал|Quarter", "Год|Year"]),
    ("WriteMode", "РежимЗаписиРегистра|RegisterWriteMode", &["Независимый|Independent", "ПодчинениеРегистратору|RecorderSubordinate"]),
    ("RegisterType", "ВидРегистраНакопления|AccumulationRegisterType", &["Остатки|Balance", "Обороты|Turnovers"]),
    ("DependenceOnCalculationTypes", "ЗависимостьОтВидовРасчета|DependenceOnCalculationTypes", &["НеЗависит|DontUse", "ПоПериодуДействия|OnActionPeriod", "ПоПериодуРегистрации|OnRegistrationPeriod"]),
    ("ReturnValuesReuse", "ПовторноеИспользованиеВозвращаемыхЗначений|ReturnValuesReuse", &["НеИспользовать|DontUse", "НаВремяВызова|DuringRequest", "НаВремяСеанса|DuringSession"]),
    ("TemplateType", "ТипМакета|TemplateType", &["ТабличныйДокумент|SpreadsheetDocument", "ДвоичныеДанные|BinaryData", "ActiveDocument|ActiveDocument", "HTMLДокумент|HTMLDocument", "ТекстовыйДокумент|TextDocument", "ГеографическаяСхема|GeographicalSchema", "СхемаКомпоновкиДанных|DataCompositionSchema", "МакетОформленияКомпоновкиДанных|DataCompositionAppearanceTemplate", "ГрафическаяСхема|GraphicalSchema", "ВнешняяКомпонента|AddIn"]),
    ("FormType", "ТипФормы|FormType", &["Управляемая|Managed", "Обычная|Ordinary"]),
    ("ParameterUseMode", "РежимИспользованияПараметраКоманды|CommandParameterUseMode", &["Одиночный|Single", "Множественный|Multiple"]),
    ("Representation", "ОтображениеКнопки|ButtonRepresentation", &["Авто|Auto", "Текст|Text", "Картинка|Picture", "КартинкаИТекст|PictureAndText"]),
    ("Category", "КатегорияГруппыКоманд|CommandGroupCategory", &["ПанельНавигации|NavigationPanel", "КоманднаяПанельФормы|FormCommandBar", "ПанельНавигацииФормы|FormNavigationPanel", "ПанельДействий|ActionsPanel"]),
    ("AutoUse", "АвтоИспользованиеОбщегоРеквизита|CommonAttributeAutoUse", USING), ("DataSeparation", "РазделениеДанныхОбщегоРеквизита|CommonAttributeDataSeparation", &["НеИспользовать|DontUse", "Разделять|Separate"]),
    ("SeparatedDataUse", "ИспользованиеРазделяемыхДанныхОбщегоРеквизита|CommonAttributeSeparatedDataUse", &["Независимо|Independently", "НезависимоИСовместно|IndependentlyAndSimultaneously"]),
    ("UsersSeparation", "РазделениеПользователейОбщегоРеквизита|CommonAttributeUsersSeparation", &["НеИспользовать|DontUse", "Разделять|Separate"]), ("AuthenticationSeparation", "РазделениеАутентификацииОбщегоРеквизита|CommonAttributeAuthenticationSeparation", &["НеИспользовать|DontUse", "Разделять|Separate"]),
    ("ConfigurationExtensionsSeparation", "РазделениеРасширенийКонфигурацииОбщегоРеквизита|CommonAttributeConfigurationExtensionsSeparation", &["НеИспользовать|DontUse", "Разделять|Separate"]),
    // the use of a common attribute by an object
    ("Item.Use", "ИспользованиеОбщегоРеквизита|CommonAttributeUse", &["Авто|Auto", "Использовать|Use", "НеИспользовать|DontUse"]),
    ("AutoRecord", "АвтоРегистрацияИзменений|AutoChangeRecord", &["Запретить|Deny", "Разрешить|Allow"]),
    ("CompatibilityMode ConfigurationExtensionCompatibilityMode", "РежимСовместимости|CompatibilityMode", &["НеИспользовать|DontUse"]),
    ("DefaultRunMode", "ОсновнойРежимЗапуска|DefaultRunMode", &["УправляемоеПриложение|ManagedApplication", "ОбычноеПриложение|OrdinaryApplication", "Авто|Auto"]),
    ("MainClientApplicationWindowMode", "РежимОсновногоОкнаКлиентскогоПриложения|MainClientApplicationWindowMode", &["Обычный|Normal", "РабочееМесто|Workplace", "ВстроенноеРабочееМесто|EmbeddedWorkplace", "ПолноэкранноеРабочееМесто|FullscreenWorkplace", "Киоск|Kiosk"]),
    ("ScriptVariant", "ВариантВстроенногоЯзыка|ScriptVariant", &["Русский|Russian", "Английский|English"]),
    ("ModalityUseMode", "РежимИспользованияМодальности|ModalityUseMode", &["НеИспользовать|DontUse", "Использовать|Use", "ИспользоватьСПредупреждениями|UseWithWarnings"]),
    ("SynchronousPlatformExtensionAndAddInCallUseMode", "РежимИспользованияСинхронныхВызововРасширенийПлатформыИВнешнихКомпонент|SynchronousPlatformExtensionAndAddInCallUseMode", &["НеИспользовать|DontUse", "Использовать|Use", "ИспользоватьСПредупреждениями|UseWithWarnings"]),
    ("InterfaceCompatibilityMode", "РежимСовместимостиИнтерфейса|InterfaceCompatibilityMode", &["Такси|Taxi", "ТаксиРазрешитьВерсия8_2|TaxiEnableVersion8_2", "Версия8_2РазрешитьТакси|Version8_2EnableTaxi", "Версия8_2|Version8_2"]),
    ("ObjectAutonumerationMode", "РежимАвтонумерацииОбъектов|ObjectAutonumerationMode", &["НеОсвобождатьАвтоматически|NotAutoFree", "ОсвобождатьАвтоматически|AutoFree"]),
    ("ReuseSessions", "ПовторноеИспользованиеСеансов|SessionReuseMode", &["НеИспользовать|DontUse", "Использовать|Use", "ИспользоватьАвтоматически|AutoUse"]),
    ("MessageDirection", "НаправлениеСообщенияКаналаСервисаИнтеграции|IntegrationServiceChannelMessageDirection", &["Отправка|Send", "Получение|Receive"]),
    ("TransferDirection", "НаправлениеПередачи|TransferDirection", &["Входной|In", "Выходной|Out", "ВходнойВыходной|InOut"]),
    ("ObjectBelonging", "ПринадлежностьОбъекта|ObjectBelonging", &["Собственный|Native", "Заимствованный|Adopted"]),
    ("ConfigurationExtensionPurpose", "НазначениеРасширенияКонфигурации|ConfigurationExtensionPurpose", &["Исправление|Patch", "Адаптация|Customization", "Дополнение|AddOn"]),
];
/// Properties that are collections, empty ones too.
const LISTS: &str = " Owners BasedOn RegisterRecords RegisteredDocuments Documents References Content DefaultRoles InputByString DataLockFields XDTOPackages BaseCalculationTypes AdditionalFullTextSearchDictionaries ";
const ARRAYS: &str = " Characteristics ChoiceParameters ChoiceParameterLinks UsePurposes ";
/// Properties that are texts even when these are digits or nothing.
const TEXTS: &str = " Name Synonym Comment ObjectPresentation ExtendedObjectPresentation ListPresentation ExtendedListPresentation RecordPresentation ExtendedRecordPresentation ExtendedPresentation Explanation Format EditFormat ToolTip Mask CodeMask TaskNumberAutoPrefix Handler Event Namespace DescriptorFileName XDTOReturningValueType XDTOValueType ProcedureName RootURL Template LocationURL LanguageCode Version Vendor UpdateCatalogAddress BriefInformation DetailedInformation Copyright VendorInformationAddress ConfigurationInformationAddress NamePrefix Shortcut HTTPMethod ExternalIntegrationServiceAddress ExternalIntegrationServiceChannelName ReceiveMessageProcessing ";
const NUMBERS: &str = " CodeLength DescriptionLength LevelCount NumberLength MaxExtDimensionCount OrderLength PeriodAdjustmentLength LineNumberLength SessionMaxAge ";
const TYPES: &str = " Type CommandParameterType Source ";
/// Yes or no; what is in none of these lists is another object or `Неопределено`.
const FLAGS: &str = " UseStandardCommands UpdateDataHistoryImmediatelyAfterWrite ExecuteAfterWriteDataHistoryVersionProcessing IncludeHelpInContents Hierarchical FoldersOnTop Autonumbering CheckUnique LimitLevelCount PostInPrivilegedMode UnpostInPrivilegedMode AutoOrderByCode ActionPeriodUse DistributedInfoBase IncludeConfigurationExtensions CreateTaskInPrivilegedMode MainFilterOnPeriod EnableTotalsSliceFirst EnableTotalsSliceLast EnableTotalsSplitting Correspondence ActionPeriod BasePeriod PasswordMode MarkNegatives MultiLine ExtendedEdit FillFromFillingValue Master MainFilter DenyIncompleteValues UseInTotals Balance BaseDimension ModifiesData Global ClientManagedApplication Server ExternalConnection ClientOrdinaryApplication Client ServerCall Privileged IncludeInCommandInterface UseOneCommand PrivilegedGetMode Nillable Transactioned UseManagedFormInOrdinaryApplication UseOrdinaryFormInManagedApplication ";

fn among(list: &str, tag: &str) -> bool { list.split(' ').any(|t| t == tag) }
fn pair(s: &str) -> (&str, &str) { s.split_once('|').unwrap_or((s, s)) }
/// The tag of a property by either name in lower case.
fn tag_of(low: &str) -> Option<&'static str> {
    static ALL: OnceLock<HashMap<String, &'static str>> = OnceLock::new();
    ALL.get_or_init(|| SCHEMA.iter().flat_map(|s| s.1.split_whitespace()).flat_map(|p| { let (r, e) = pair(p); [(r.to_lowercase(), e), (e.to_lowercase(), e)] }).collect()).get(low).copied()
}
type Set = (&'static str, &'static str, &'static [&'static str]);
fn set_of(owner: &str, tag: &str) -> Option<&'static Set> { let own = format!("{owner}.{tag}"); VALUES.iter().find(|v| among(v.0, &own)).or_else(|| VALUES.iter().find(|v| among(v.0, tag))) }
/// The value of an enumeration of properties. Its name is the first one it has.
fn one_of(s: &Set, text: &str) -> Option<Value> {
    let kind = pair(s.1.split(' ').next()?).0;
    if let Some(v) = s.2.iter().map(|v| pair(v)).find(|v| v.1.eq_ignore_ascii_case(text) || crate::fast::is(v.0, &crate::fast::low(text))) { return Some(Value::Sys(kind.into(), v.0.into())) }
    // `Version8_3_24`: there will be new ones
    let low = text.to_lowercase();
    let n = low.strip_prefix("version").or_else(|| low.strip_prefix("версия"))?;
    (kind == "РежимСовместимости" && n.starts_with(|c: char| c.is_ascii_digit())).then(|| Value::Sys(kind.into(), format!("Версия{n}").into()))
}
/// `Метаданные.СвойстваОбъектов.Проведение.Разрешить`, `path` is what comes after the first word.
pub(crate) fn property_value(path: Option<&str>, low: &str) -> Option<Value> {
    let by = |n: &str| VALUES.iter().find(|v| v.1.split(' ').any(|p| { let (r, e) = pair(p); crate::fast::is(r, n) || crate::fast::is(e, n) }));
    match path { None => by(low).map(|_| value(&format!("СвойстваОбъектов.{low}"))), Some(p) => one_of(by(p)?, low) }
}
/// Names of tabular sections of the platform in files.
const TABS: [(&str, &str); 4] = [("ВидыСубконто", "ExtDimensionTypes"), ("ВедущиеВидыРасчета", "LeadingCalculationTypes"), ("ВытесняющиеВидыРасчета", "DisplacingCalculationTypes"), ("БазовыеВидыРасчета", "BaseCalculationTypes")];
/// Whether the platform itself gives this tabular section.
pub(crate) fn given_tab(k: Kind, name: &str) -> bool { matches!((k, name), (Kind::Accounts, "ВидыСубконто")) || k == Kind::CalcTypes && TABS[1..].iter().any(|t| t.0 == name) }
/// Parts that have files of their own: the word and the folder.
const APART: [(&str, &str); 4] = [("Форма", "Forms"), ("Макет", "Templates"), ("Подсистема", "Subsystems"), ("Перерасчет", "Recalculations")];

impl El {
    fn read(cfg: &crate::meta::Config, n: N) -> El {
        let tag = n.tag_name().name();
        let kids: Vec<N> = n.children().filter(|c| c.is_element() && c.tag_name().name() != "InternalInfo").collect();
        let typed = kids.iter().any(|k| matches!(k.tag_name().name(), "Type" | "TypeSet") && k.tag_name().namespace().is_some_and(|s| s.ends_with("/data/core")));
        let item = kids.iter().any(|k| child(*k, "content").is_some() || child(*k, "lang").is_some());
        El {
            tag: tag.into(), name: n.attribute("name").or_else(|| n.attribute("from")).unwrap_or("").into(), ty: n.attribute(("http://www.w3.org/2001/XMLSchema-instance", "type")).unwrap_or("").rsplit(':').next().unwrap_or("").into(),
            text: if kids.is_empty() { n.text().unwrap_or("").trim().into() } else { String::new() }, title: item.then(|| cfg.say(n)), types: typed.then(|| crate::meta::type_of(cfg, n)),
            kids: if typed || item { vec![] } else { kids.into_iter().map(|k| El::read(cfg, k)).collect() },
        }
    }
    fn kid(&self, tag: &str) -> Option<&El> { self.kids.iter().find(|k| k.tag == tag) }
    fn say(&self, tag: &str) -> &str { self.kid(tag).map_or("", |k| &k.text) }
    /// `Имя` of a part; forms, templates and subsystems are only named.
    fn called(&self) -> &str { match self.kid("Properties") { Some(p) => p.say("Name"), None => &self.text } }
}
fn array(v: Vec<Value>) -> Value { Value::obj(Obj::Fixed(Rc::new(Obj::Array(RefCell::new(v))))) }

impl Interp {
    /// Names of files `*.xml` in a folder.
    pub(crate) fn names_in(&self, dir: &Path) -> Rc<Vec<String>> { self.described.dirs.borrow_mut().entry(dir.into()).or_insert_with(|| Rc::new(crate::metadata::names(dir))).clone() }
    fn file(&self, f: PathBuf) -> Option<Rc<El>> {
        if let Some(e) = self.described.files.borrow().get(&f) { return e.clone() }
        let e = crate::meta::read(&f).ok().and_then(|t| { let d = crate::meta::parse(&f, &t).ok()?; let r = d.root_element(); let n = if r.tag_name().name() == "MetaDataObject" { r.children().find(|c| c.is_element())? } else { r }; Some(Rc::new(El::read(&self.cfg, n))) });
        let mut all = self.described.files.borrow_mut();
        if all.len() >= FILES { all.clear() }
        all.insert(f, e.clone());
        e
    }
    /// The element of a full name; `f` gets it and its tag. `None` in place of the element: the file does not speak of it, but the platform has it.
    fn meta_told<T>(&self, path: &str, f: impl FnOnce(Option<&El>, &str) -> T) -> Option<T> {
        if path.is_empty() { return self.file(self.cfg.root.join("Configuration.xml")).map(|e| f(Some(&e), "Configuration")) }
        let p: Vec<&str> = path.split('.').collect();
        let outer = crate::outer::word(&p[0].to_lowercase()).and_then(|r| Some((self.outer_by(r, &p.get(1)?.to_lowercase())?, if r { "ExternalReport" } else { "ExternalDataProcessor" })));
        let (folder, tag) = if let Some((_, tag)) = outer { ("", tag) } else { Kind::ALL.into_iter().find(|k| k.ru() == p[0]).map(|k| (k.folder(), k.tag())).or_else(|| OTHERS.iter().find(|o| o.1 == p[0]).map(|o| (o.0, o.2)))? };
        let mut dir = match outer { Some((m, _)) => self.meta(m).dir.clone(), None => self.cfg.root.join(folder).join(p.get(1)?) };
        let (mut rest, mut tag) = (&p[2..], tag);
        while let [w, n, more @ ..] = rest { let Some(a) = APART.iter().find(|a| a.0 == *w) else { break }; dir = dir.join(a.1).join(n); tag = english(w)?; rest = more }
        let root = self.file(dir.with_file_name(format!("{}.xml", dir.file_name()?.to_string_lossy())))?;
        let mut at = Some(&*root);
        for x in rest.chunks(2) {
            let [w, n] = x else { return None };
            tag = english(w)?;
            at = match *w {
                "СтандартныйРеквизит" | "СтандартнаяТабличнаяЧасть" => {
                    let low = n.to_lowercase();
                    let en = TABS.iter().find(|t| t.0 == *n).map(|t| t.1).or(crate::meta::std_en(&low)).unwrap_or(n);
                    at.and_then(|e| e.kid("Properties").unwrap_or(e).kid(if tag == "StandardAttribute" { "StandardAttributes" } else { "StandardTabularSections" })).and_then(|l| l.kids.iter().find(|k| k.name.eq_ignore_ascii_case(en) || crate::fast::is(&k.name, &low)))
                }
                "ЭлементСостава" => { let l = self.content(&p[..2], at)?; let k = l.into_iter().find(|k| self.full_name(k.say("Metadata")).is_some_and(|m| m.replace('.', ":") == *n))?; return Some(f(Some(&k), "Item")) }
                _ => Some(at?.kid("ChildObjects")?.kids.iter().find(|k| k.tag == tag && k.called() == *n)?),
            };
        }
        Some(f(at, tag))
    }
    /// Elements of `Состав` that say something of their objects: those of an exchange plan are in another file.
    fn content(&self, of: &[&str], at: Option<&El>) -> Option<Vec<Rc<El>>> {
        // a functional option only names its objects
        let bare = |k: &El| Rc::new(El { tag: k.tag.clone(), name: String::new(), ty: String::new(), text: String::new(), title: None, types: None, kids: vec![El { tag: "Metadata".into(), name: String::new(), ty: String::new(), text: k.text.clone(), title: None, types: None, kids: vec![] }] });
        let copy = |e: &El| e.kids.iter().map(|k| if k.kids.is_empty() { bare(k) } else { Rc::new(El { tag: k.tag.clone(), name: String::new(), ty: String::new(), text: String::new(), title: None, types: None, kids: k.kids.iter().map(|x| El { tag: x.tag.clone(), name: x.name.clone(), ty: x.ty.clone(), text: x.text.clone(), title: None, types: None, kids: vec![] }).collect() }) }).collect();
        if of[0] == Kind::Exchange.ru() { if let Some(e) = self.file(self.cfg.root.join("ExchangePlans").join(of[1]).join("Ext/Content.xml")) { return Some(copy(&e)) } }
        Some(copy(at?.kid("Properties")?.kid("Content")?))
    }
    /// Names of parts with this tag; `None`: such an object has no such parts.
    pub(crate) fn told_parts(&self, path: &str, tag: &str) -> Option<Vec<String>> {
        self.meta_told(path, |e, own| HAS.iter().any(|h| h.0 == tag && among(h.1, own)).then(|| {
            let mut v: Vec<String> = e.and_then(|e| e.kid("ChildObjects")).iter().flat_map(|c| &c.kids).filter(|k| k.tag == tag).map(|k| k.called().to_string()).collect();
            if own == "Configuration" { v.clear() }
            v
        })).flatten()
    }
    /// A property as the file has it; `None`: there is no such property.
    pub(crate) fn told_get(&self, path: &str, low: &str) -> Res<Option<Value>> {
        // the use of one object by an exchange plan or a common attribute
        let tag = match low { "метаданные" | "metadata" => "Metadata", "объект" | "object" if path.contains(".ЭлементСостава.") => "Metadata", "авторегистрация" | "autorecord" => "AutoRecord", _ => match tag_of(low) { Some(t) => t, None => return Ok(None) } };
        let got = self.meta_told(path, |e, own| -> Res<Option<Value>> {
            if tag == "Content" && matches!(own, "ExchangePlan" | "FunctionalOption") || own == "CommonAttribute" && tag == "Content" {
                let p: Vec<&str> = path.split('.').collect();
                let all = self.content(&p, e).unwrap_or_default().iter().filter_map(|k| self.full_name(k.say("Metadata"))).map(|m| format!("{path}.ЭлементСостава.{}", m.replace('.', ":"))).collect();
                return Ok(Some(Value::obj(Obj::MetaList(all))))
            }
            if let Some(x) = e.and_then(|e| e.kid("Properties").unwrap_or(e).kid(tag)) { return self.told_value(own, x).map(Some) }
            if !SCHEMA.iter().any(|s| (s.0 == "*" || among(s.0, own)) && s.1.split_whitespace().any(|p| pair(p).1 == tag)) { return Ok(None) }
            Ok(Some(self.silent(own, tag)))
        });
        got.unwrap_or(Ok(None))
    }
    /// What a property is when the file has nothing for it.
    fn silent(&self, own: &str, tag: &str) -> Value {
        // `БыстрыйВыбор` of an object is yes or no, of an attribute one of three; `Использование` of a parameter is a list
        if tag == "QuickChoice" && !matches!(own, "Attribute" | "Dimension" | "Resource" | "StandardAttribute" | "AddressingAttribute" | "CommonAttribute" | "Constant") { return Value::Bool(false) }
        if among(LISTS, tag) || (own, tag) == ("FunctionalOptionsParameter", "Use") { return Value::obj(Obj::MetaList(vec![])) }
        if among(ARRAYS, tag) { return array(vec![]) }
        if among(TYPES, tag) { return Value::obj(Obj::Types(Ty::default())) }
        if let Some(v) = set_of(own, tag).and_then(|s| one_of(s, pair(s.2[0]).1)) { return v }
        if among(TEXTS, tag) { Value::str("") } else if among(NUMBERS, tag) { Value::int(0) } else if among(FLAGS, tag) { Value::Bool(false) } else { Value::Undefined }
    }
    fn told_value(&self, own: &str, e: &El) -> Res {
        let tag = e.tag.as_str();
        // another object, wherever it is named
        let named = |t: &str| self.full_name(t).map_or(Value::Undefined, |p| value(&p));
        if let Some(t) = &e.types { return Ok(Value::obj(Obj::Types(t.clone()))) }
        if let Some(t) = &e.title { return Ok(Value::str(t)) }
        if tag == "Characteristics" {
            return Ok(array(e.kids.iter().map(|c| {
                let (none, mut v) = (El { tag: String::new(), name: String::new(), ty: String::new(), text: String::new(), kids: vec![], title: None, types: None }, vec![]);
                let (t, x) = (c.kid("CharacteristicTypes").unwrap_or(&none), c.kid("CharacteristicValues").unwrap_or(&none));
                v.push(("ТипыХарактеристик", named(&t.name)));
                for (n, k) in [("ПолеКлюча", "KeyField"), ("ПолеОтбораВидов", "TypesFilterField"), ("ПолеПутиКДанным", "DataPathField"), ("ПолеИспользованияНесколькихЗначений", "MultipleValuesUseField")] { v.push((n, named(t.say(k)))) }
                v.push(("ЗначениеОтбораВидов", t.kid("TypesFilterValue").map_or(Value::Undefined, |k| self.told_plain(k))));
                v.push(("ЗначенияХарактеристик", named(&x.name)));
                for (n, k) in [("ПолеОбъекта", "ObjectField"), ("ПолеВида", "TypeField"), ("ПолеЗначения", "ValueField"), ("ПолеКлючаНесколькихЗначений", "MultipleValuesKeyField"), ("ПолеПорядкаНесколькихЗначений", "MultipleValuesOrderField")] { v.push((n, named(x.say(k)))) }
                props("ОписаниеХарактеристики", v)
            }).collect::<Res<_>>()?))
        }
        if tag == "ChoiceParameters" { return Ok(array(e.kids.iter().map(|k| props("ПараметрВыбора", vec![("Имя", Value::str(&k.name)), ("Значение", k.kid("value").map_or(Value::Undefined, |v| self.told_plain(v)))])).collect::<Res<_>>()?)) }
        if tag == "ChoiceParameterLinks" {
            let change = |t: &str| Value::Sys("РежимИзмененияСвязанногоЗначения".into(), if t == "DontChange" { "НеИзменять" } else { "Очищать" }.into());
            return Ok(array(e.kids.iter().map(|k| props("СвязьПараметраВыбора", vec![("Имя", Value::str(k.say("Name"))), ("ПутьКДанным", Value::str(k.say("DataPath"))), ("ИзменениеЗначения", change(k.say("ValueChange")))])).collect::<Res<_>>()?))
        }
        if tag == "LinkByType" { return if e.kids.is_empty() { Ok(Value::Undefined) } else { props("СвязьПоТипу", vec![("ПутьКДанным", Value::str(e.say("DataPath"))), ("ЭлементСвязи", Value::int(e.say("LinkItem").parse().unwrap_or(0)))]) } }
        if among(ARRAYS, tag) { return Ok(array(e.kids.iter().map(|k| Value::str(&k.text)).collect())) }
        if among(LISTS, tag) || (own, tag) == ("FunctionalOptionsParameter", "Use") { return Ok(Value::obj(Obj::MetaList(e.kids.iter().filter_map(|k| self.full_name(if k.kids.is_empty() { &k.text } else { k.say("Metadata") })).map(|n| n.to_string()).collect()))) }
        // a picture or a schedule: the object it names, if it names one
        if !e.kids.is_empty() { return Ok(e.kids.iter().find(|k| !k.text.is_empty()).map_or(Value::Undefined, |k| named(&k.text))) }
        let t = e.text.as_str();
        if !e.ty.is_empty() { return Ok(self.told_plain(e)) }
        if t.is_empty() { return Ok(self.silent(own, tag)) }
        // a common module that is called when something happens, without the word of its kind
        if tag == "Handler" { return Ok(Value::str(t.strip_prefix("CommonModule.").unwrap_or(t))) }
        if tag == "Event" { return Ok(Value::str(EVENTS.iter().find(|x| x.1 == t).map_or(t, |x| x.0))) }
        if tag == "Metadata" { return Ok(named(t)) }
        if among(TEXTS, tag) { return Ok(Value::str(t)) }
        if matches!(t, "true" | "false") { return Ok(Value::Bool(t == "true")) }
        if let Some(v) = set_of(own, tag).and_then(|s| one_of(s, t)) { return Ok(v) }
        if let Ok(n) = t.parse() { return Ok(Value::Num(n)) }
        Ok(self.full_name(t).map_or_else(|| if t.contains('.') && !t.contains(' ') { Value::Undefined } else { Value::str(t) }, |p| value(&p)))
    }
    fn told_plain(&self, e: &El) -> Value { if e.ty.is_empty() && e.text.is_empty() { Value::Undefined } else { crate::form::literal(&self.cfg, &e.ty, &e.text) } }
}
/// Events of subscriptions; the file has the English names.
const EVENTS: [(&str, &str); 15] = [
    ("ПередЗаписью", "BeforeWrite"), ("ПриЗаписи", "OnWrite"), ("ПередУдалением", "BeforeDelete"), ("ОбработкаПроведения", "Posting"), ("ОбработкаУдаленияПроведения", "UndoPosting"), ("ОбработкаЗаполнения", "Filling"), ("ОбработкаПроверкиЗаполнения", "FillCheckProcessing"), ("ПриКопировании", "OnCopy"),
    ("ПриУстановкеНовогоНомера", "OnSetNewNumber"), ("ПриУстановкеНовогоКода", "OnSetNewCode"), ("ОбработкаПолученияДанныхВыбора", "ChoiceDataGetProcessing"), ("ОбработкаПолученияФормы", "FormGetProcessing"), ("ОбработкаПолученияПредставления", "PresentationGetProcessing"), ("ОбработкаПолученияПолейПредставления", "PresentationFieldsGetProcessing"), ("ПередЗаписьюВерсииИсторииДанных", "BeforeWriteDataHistoryVersion"),
];
/// The tag of a part by the word of a full name.
fn english(w: &str) -> Option<&'static str> { match w { "ТабличнаяЧасть" => Some("TabularSection"), "Перерасчет" => Some("Recalculation"), "ЭлементСостава" => Some("Item"), w => PARTS.iter().find(|p| p.0 == w).map(|p| p.1) } }
#[test]
fn names_of_properties_are_whole() {
    for (_, p) in SCHEMA { for p in p.split_whitespace() { assert!(p.split('|').count() == 2, "{p}"); let t = pair(p).1; assert!([LISTS, ARRAYS, TYPES, TEXTS, NUMBERS, FLAGS].iter().filter(|l| among(l, t)).count() < 2, "{t} is in two lists"); } }
    for (_, n, v) in VALUES { for x in n.split(' ').chain(v.iter().copied()) { assert!(x.split('|').count() == 2, "{x}") } }
}
