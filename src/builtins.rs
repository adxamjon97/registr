//! Global functions, constructors and system enumerations.
use std::collections::HashMap;
use crate::meta::{Kind, Ty};
use crate::interp::{idx, num, secs, struct_put, truth, Exc, Interp, Res};
use crate::objects::*;
use crate::value::{self, Value};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The names of a system enumeration and of its values: `Русское|English`.
const ENUMS: &[(&str, &[&str])] = &[
    ("ХешФункция|HashFunction", &["CRC32", "MD5", "SHA1", "SHA256", "SHA512"]),
    ("РежимСохраненияПутейZIP|ZIPStorePathMode", &["НеСохранятьПути|DontStorePath", "СохранятьОтносительныеПути|StoreRelativePath", "СохранятьПолныеПути|StoreFullPath"]),
    ("РежимОбработкиПодкаталоговZIP|ZIPSubDirProcessingMode", &["НеОбрабатывать|DontProcess", "ОбрабатыватьРекурсивно|ProcessRecursively"]),
    ("РежимВосстановленияПутейФайловZIP|ZIPRestoreFilePathsMode", &["Восстанавливать|Restore", "НеВосстанавливать|DontRestore"]),
    ("МетодСжатияZIP|ZIPCompressionMethod", &["Сжатие|Deflate", "Копирование|Copy", "BZIP2"]),
    ("УровеньСжатияZIP|ZIPCompressionLevel", &["Минимальный|Minimum", "Оптимальный|Optimal", "Максимальный|Maximum"]),
    ("МетодШифрованияZIP|ZIPEncryptionMethod", &["Zip20", "AES128", "AES192", "AES256"]),
    ("КодировкаИменФайловВZipФайле|FileNamesEncodingInZipFile", &["Авто|Auto", "UTF8", "КодировкаОСДополнительноUTF8|OSEncodingWithUTF8"]),
    ("РежимОткрытияФайла|FileOpenMode", &["Дописать|Append", "Обрезать|Truncate", "Открыть|Open", "ОткрытьИлиСоздать|OpenOrCreate", "Создать|Create", "СоздатьНовый|CreateNew"]),
    ("ДоступКФайлу|FileAccess", &["Запись|Write", "Чтение|Read", "ЧтениеИЗапись|ReadAndWrite"]),
    ("ПозицияВПотоке|PositionInStream", &["Начало|Begin", "Текущая|Current", "Конец|End"]),
    ("ПорядокБайтов|ByteOrder", &["LittleEndian", "BigEndian"]),
    ("ИспользованиеByteOrderMark|ByteOrderMarkUse", &["Авто|Auto", "Использовать|Use", "НеИспользовать|DontUse"]),
    ("СпособКодированияСтроки|StringEncodingMethod", &["КодировкаURL|URLEncoding", "URLВКодировкеURL|URLInURLEncoding"]),
    ("ПротоколИнтернетПочты|InternetMailProtocol", &["SMTP", "POP3", "IMAP"]),
    ("СпособSMTPАутентификации|SMTPAuthenticationMode", &["БезАутентификации|None", "ПоУмолчанию|Default", "CRAMMD5", "Login", "Plain"]),
    ("СпособPOP3Аутентификации|POP3AuthenticationMode", &["APOP", "CRAMMD5", "Обычная|General"]),
    ("СпособIMAPАутентификации|IMAPAuthenticationMode", &["ПоУмолчанию|Default", "CRAMMD5", "Login", "Plain"]),
    ("ТипТекстаПочтовогоСообщения|InternetMailTextType", &["ПростойТекст|PlainText", "HTML", "РазмеченныйТекст|RichText"]),
    ("ВажностьИнтернетПочтовогоСообщения|InternetMailMessageImportance", &["Высокая|High", "Наивысшая|Highest", "Наименьшая|Lowest", "Низкая|Low", "Обычная|Normal"]),
    ("СтатусРазбораИнтернетПочтовогоСообщения|InternetMailMessageParseStatus", &["ОшибокНеОбнаружено|ErrorsNotDetected", "ОбнаруженыОшибки|ErrorsDetected"]),
    ("ОбработкаТекстаИнтернетПочтовогоСообщения|InternetMailTextProcessing", &["Обрабатывать|Process", "НеОбрабатывать|DontProcess"]),
    ("СпособКодированияНеASCIIСимволовИнтернетПочтовогоСообщения|InternetMailMessageNonASCIISymbolsEncodingMode", &["MIME", "QuotedPrintable", "БезКодирования|None"]),
    ("ВидДвиженияНакопления|AccumulationRecordType", &["Приход|Receipt", "Расход|Expense"]),
    ("ВидДвиженияБухгалтерии|AccountingRecordType", &["Дебет|Debit", "Кредит|Credit"]),
    ("ВидСчета|AccountType", &["Активный|Active", "Пассивный|Passive", "АктивноПассивный|ActivePassive"]),
    ("ВидПериодаРегистраРасчета|CalculationRegisterPeriodType", &["ПериодДействия|ActionPeriod", "БазовыйПериод|BasePeriod", "ПериодРегистрации|RegistrationPeriod", "ФактическийПериодДействия|ActualActionPeriod"]),
    ("ВидГраницы|BoundaryType", &["Включая|Including", "Исключая|Excluding"]),
    ("РежимЗаписиДокумента|DocumentWriteMode", &["Запись|Write", "Проведение|Posting", "ОтменаПроведения|UndoPosting"]),
    ("РежимБлокировкиДанных|DataLockMode", &["Исключительный|Exclusive", "Разделяемый|Shared"]),
    ("ОперативноеПроведение|RealTimePosting", &["Разрешить|Allow", "Запретить|Deny"]),
    ("РежимПроведенияДокумента|DocumentPostingMode", &["Оперативный|RealTime", "Неоперативный|Regular"]),
    ("ОбходРезультатаЗапроса|QueryResultIteration", &["Прямой|Linear", "ПоГруппировкам|ByGroups", "ПоГруппировкамСИерархией|ByGroupsWithHierarchy"]),
    ("НаправлениеПоиска|SearchDirection", &["СНачала|FromBegin", "СКонца|FromEnd"]),
    ("ТипЗаписиЗапроса|QueryRecordType", &["ДетальнаяЗапись|DetailRecord", "ИтогПоГруппировке|GroupTotal", "ИтогПоИерархии|TotalByHierarchy", "ОбщийИтог|Overall"]),
    ("СтатусСообщения|MessageStatus", &["БезСтатуса|WithoutStatus", "Обычное|Ordinary", "Информация|Information", "Внимание|Attention", "Важное|Important", "ОченьВажное|VeryImportant"]),
    ("УровеньЖурналаРегистрации|EventLogLevel", &["Ошибка|Error", "Предупреждение|Warning", "Информация|Information", "Примечание|Note"]),
    ("СтатусТранзакцииЗаписиЖурналаРегистрации|EventLogEntryTransactionStatus", &["Зафиксирована|Committed", "НеЗавершена|Unfinished", "НетТранзакции|NotApplicable", "Отменена|RolledBack"]),
    ("РежимТранзакцииЗаписиЖурналаРегистрации|EventLogEntryTransactionMode", &["Независимая|Independent", "Транзакционная|Transactional"]),
    ("ТипПлатформы|PlatformType", &["Linux_x86|Linux_x86", "Linux_x86_64|Linux_x86_64", "Linux_ARM64|Linux_ARM64", "Linux_E2K|Linux_E2K", "MacOS_x86|MacOS_x86", "MacOS_x86_64|MacOS_x86_64", "Windows_x86|Windows_x86", "Windows_x86_64|Windows_x86_64"]),
    ("СкоростьКлиентскогоСоединения|ClientConnectionSpeed", &["Обычная|Normal", "Низкая|Low"]),
    ("РежимОсновногоОкнаКлиентскогоПриложения|MainClientApplicationWindowMode", &["Обычный|Normal", "РабочееМесто|Workplace", "ВстроенноеРабочееМесто|EmbeddedWorkplace", "ПолноэкранноеРабочееМесто|FullscreenWorkplace", "Киоск|Kiosk"]),
    ("ВидКлиентскогоПриложения|ClientApplicationType", &["ТонкийКлиент|ThinClient", "ТолстыйКлиент|ThickClient", "ВебКлиент|WebClient", "МобильныйКлиент|MobileClient"]),
    ("РежимДиалогаВопрос|QuestionDialogMode", &["ДаНет|YesNo", "ДаНетОтмена|YesNoCancel", "ОК|OK", "ОКОтмена|OKCancel", "ПовторитьОтмена|RetryCancel", "ПрерватьПовторитьПропустить|AbortRetryIgnore"]),
    ("КодВозвратаДиалога|DialogReturnCode", &["Да|Yes", "Нет|No", "ОК|OK", "Отмена|Cancel", "Повторить|Retry", "Прервать|Abort", "Пропустить|Ignore", "Таймаут|Timeout"]),
    ("РежимОткрытияОкнаФормы|FormWindowOpeningMode", &["Независимый|Independent", "БлокироватьВесьИнтерфейс|LockWholeInterface", "БлокироватьОкноВладельца|LockOwnerWindow"]),
    ("ВидСравненияКомпоновкиДанных|DataCompositionComparisonType", &["Равно|Equal", "НеРавно|NotEqual", "Больше|Greater", "БольшеИлиРавно|GreaterOrEqual", "Меньше|Less", "МеньшеИлиРавно|LessOrEqual", "ВСписке|InList", "НеВСписке|NotInList", "Содержит|Contains", "НеСодержит|NotContains", "НачинаетсяС|BeginsWith", "НеНачинаетсяС|NotBeginsWith", "Заполнено|Filled", "НеЗаполнено|NotFilled", "ВИерархии|InHierarchy", "НеВИерархии|NotInHierarchy", "ВСпискеПоИерархии|InListByHierarchy", "НеВСпискеПоИерархии|NotInListByHierarchy", "Подобно|Like", "НеПодобно|NotLike"]),
    ("НаправлениеСортировки|SortDirection", &["Возр|Asc", "Убыв|Desc"]),
    ("НаправлениеСортировкиКомпоновкиДанных|DataCompositionSortDirection", &["Возр|Asc", "Убыв|Desc"]),
    ("ТипГруппыЭлементовОтбораКомпоновкиДанных|DataCompositionFilterItemsGroupType", &["ГруппаИ|AndGroup", "ГруппаИли|OrGroup", "ГруппаНе|NotGroup"]),
    ("ТипГруппировкиКомпоновкиДанных|DataCompositionGroupType", &["Элементы|Items", "Иерархия|Hierarchy", "ТолькоИерархия|HierarchyOnly"]),
    ("ТипДополненияПериодаКомпоновкиДанных|DataCompositionPeriodAdditionType", &["БезДополнения|None", "Секунда|Second", "Минута|Minute", "Час|Hour", "День|Day", "Неделя|Week", "Месяц|Month", "Квартал|Quarter", "Полугодие|HalfYear", "Год|Year"]),
    ("РасположениеИтоговКомпоновкиДанных|DataCompositionTotalPlacement", &["Авто|Auto", "Начало|Begin", "Конец|End", "НачалоИКонец|BeginAndEnd", "Нет|None"]),
    ("ТипВыводаТекстаКомпоновкиДанных|DataCompositionTextOutputType", &["Авто|Auto", "Выводить|Output", "НеВыводить|DontOutput"]),
    ("РасположениеПоляКомпоновкиДанных|DataCompositionFieldPlacement", &["Авто|Auto", "Вместе|Together", "Горизонтально|Horizontally", "Вертикально|Vertically", "ОтдельнаяКолонка|SpecialColumn"]),
    ("РасположениеРеквизитовКомпоновкиДанных|DataCompositionAttributesPlacement", &["Авто|Auto", "Вместе|Together", "Отдельно|Separately", "ВместеСВладельцем|WithOwnerField", "ВОтдельныхКолонках|SpecialPosition"]),
    ("РасположениеРесурсовКомпоновкиДанных|DataCompositionResourcesPlacement", &["Горизонтально|Horizontally", "Вертикально|Vertically"]),
    ("РежимОтображенияЭлементаНастройкиКомпоновкиДанных|DataCompositionSettingsItemViewMode", &["Авто|Auto", "БыстрыйДоступ|QuickAccess", "Обычный|Normal", "Недоступный|Inaccessible"]),
    ("ИспользованиеПараметраКомпоновкиДанных|DataCompositionParameterUse", &["Авто|Auto", "Всегда|Always"]),
    ("ИспользованиеУсловногоОформленияКомпоновкиДанных|DataCompositionConditionalAppearanceUse", &["Использовать|Use", "НеИспользовать|DontUse"]),
    ("ТипЗаголовкаПолейКомпоновкиДанных|DataCompositionFieldsTitleType", &["Авто|Auto", "Полный|Full", "Краткий|Short"]),
    ("ВариантСтандартногоПериода|StandardPeriodVariant", &["Произвольный|Custom", "Сегодня|Today", "Вчера|Yesterday", "Завтра|Tomorrow", "ЭтаНеделя|ThisWeek", "ПрошлаяНеделя|LastWeek", "СледующаяНеделя|NextWeek", "ЭтотМесяц|ThisMonth", "ПрошлыйМесяц|LastMonth", "СледующийМесяц|NextMonth", "ЭтотКвартал|ThisQuarter", "ПрошлыйКвартал|LastQuarter", "СледующийКвартал|NextQuarter", "ЭтоПолугодие|ThisHalfYear", "ПрошлоеПолугодие|LastHalfYear", "СледующееПолугодие|NextHalfYear", "ЭтотГод|ThisYear", "ПрошлыйГод|LastYear", "СледующийГод|NextYear", "Последние7Дней|Last7Days", "Следующие7Дней|Next7Days", "СНачалаЭтойНедели|FromBeginningOfThisWeek", "СНачалаЭтогоМесяца|FromBeginningOfThisMonth", "СНачалаЭтогоКвартала|FromBeginningOfThisQuarter", "СНачалаЭтогоПолугодия|FromBeginningOfThisHalfYear", "СНачалаЭтогоГода|FromBeginningOfThisYear", "ДоКонцаЭтойНедели|TillEndOfThisWeek", "ДоКонцаЭтогоМесяца|TillEndOfThisMonth", "ДоКонцаЭтогоКвартала|TillEndOfThisQuarter", "ДоКонцаЭтогоПолугодия|TillEndOfThisHalfYear", "ДоКонцаЭтогоГода|TillEndOfThisYear", "ПрошлаяНеделяДоТакогоЖеДняНедели|LastWeekTillSameWeekDay", "ПрошлыйМесяцДоТакойЖеДаты|LastMonthTillSameDate", "ПрошлыйКварталДоТакойЖеДаты|LastQuarterTillSameDate", "ПрошлыйГодДоТакойЖеДаты|LastYearTillSameDate"]),
    ("ВариантСтандартнойДатыНачала|StandardBeginningDateVariant", &["ПроизвольнаяДата|Custom", "НачалоЭтогоДня|BeginningOfThisDay", "НачалоПрошлогоДня|BeginningOfLastDay", "НачалоСледующегоДня|BeginningOfNextDay", "НачалоЭтойНедели|BeginningOfThisWeek", "НачалоПрошлойНедели|BeginningOfLastWeek", "НачалоСледующейНедели|BeginningOfNextWeek", "НачалоЭтогоМесяца|BeginningOfThisMonth", "НачалоПрошлогоМесяца|BeginningOfLastMonth", "НачалоСледующегоМесяца|BeginningOfNextMonth", "НачалоЭтогоКвартала|BeginningOfThisQuarter", "НачалоПрошлогоКвартала|BeginningOfLastQuarter", "НачалоЭтогоПолугодия|BeginningOfThisHalfYear", "НачалоЭтогоГода|BeginningOfThisYear", "НачалоПрошлогоГода|BeginningOfLastYear", "НачалоСледующегоГода|BeginningOfNextYear"]),
    ("ВидПоляФормы|FormFieldType", &["ПолеВвода|InputField", "ПолеНадписи|LabelField", "ПолеФлажка|CheckBoxField", "ПолеПереключателя|RadioButtonField", "ПолеКартинки|PictureField", "ПолеТабличногоДокумента|SpreadsheetDocumentField", "ПолеТекстовогоДокумента|TextDocumentField", "ПолеHTMLДокумента|HTMLDocumentField", "ПолеГеографическойСхемы|GeographicalSchemaField", "ПолеPDFДокумента|PDFDocumentField"]),
    ("ВидГруппыФормы|FormGroupType", &["ОбычнаяГруппа|UsualGroup", "Страницы|Pages", "Страница|Page", "ГруппаКолонок|ColumnGroup", "КоманднаяПанель|CommandBar", "Подменю|Popup", "ГруппаКнопок|ButtonGroup"]),
    ("ВидПереключателя|RadioButtonType", &["Авто|Auto", "Переключатель|RadioButtons", "Тумблер|Tumbler"]),
    ("ВидФлажка|CheckBoxType", &["Авто|Auto", "Флажок|CheckBox", "Выключатель|Switcher", "Тумблер|Tumbler"]),
    ("ВидКнопкиФормы|FormButtonType", &["ОбычнаяКнопка|UsualButton", "Гиперссылка|Hyperlink", "КнопкаКоманднойПанели|CommandBarButton", "ГиперссылкаКоманднойПанели|CommandBarHyperlink"]),
    ("ВидДекорацииФормы|FormDecorationType", &["Надпись|Label", "Картинка|Picture"]),
    ("ГруппировкаПодчиненныхЭлементовФормы|ChildFormItemsGroup", &["Вертикальная|Vertical", "Горизонтальная|Horizontal", "ГоризонтальнаяЕслиВозможно|HorizontalIfPossible", "ГоризонтальнаяВсегда|AlwaysHorizontal"]),
    ("ЧастиДаты|DateFractions", &["Дата|Date", "Время|Time", "ДатаВремя|DateTime"]),
    ("ПроверкаЗаполнения|FillChecking", &["НеПроверять|DontCheck", "ВыдаватьОшибку|ShowError"]),
    ("ТекстКлавишиВводаЭкраннойКлавиатуры|OnScreenKeyboardReturnKeyText", &["Авто|Auto", "Ввод|Return", "Готово|Done", "Далее|Next", "Найти|Search", "Перейти|Go", "Отправить|Send"]),
    ("КодировкаТекста|TextEncoding", &["ANSI|ANSI", "OEM|OEM", "UTF16|UTF16", "UTF8|UTF8", "UTF8БезBOM|UTF8NoBOM", "Системная|System"]),
    ("ОриентацияСтраницы|PageOrientation", &["Портрет|Portrait", "Ландшафт|Landscape"]),
    ("РежимИспользованияДиалогаПечати|PrintDialogUseMode", &["Использовать|Use", "НеИспользовать|DontUse"]),
    ("ИсторияВыбораПриВводе|ChoiceHistoryOnInput", &["Авто|Auto", "НеИспользовать|DontUse"]),
    ("ОтображениеКнопки|ButtonRepresentation", &["Авто|Auto", "Картинка|Picture", "КартинкаИТекст|PictureAndText", "Текст|Text"]),
    ("Клавиша|Key", &["Нет|None", "A|A", "B|B", "C|C", "D|D", "E|E", "F|F", "G|G", "H|H", "I|I", "J|J", "K|K", "L|L", "M|M", "N|N", "O|O", "P|P", "Q|Q", "R|R", "S|S", "T|T", "U|U", "V|V", "W|W", "X|X", "Y|Y", "Z|Z", "_0|_0", "_1|_1", "_2|_2", "_3|_3", "_4|_4", "_5|_5", "_6|_6", "_7|_7", "_8|_8", "_9|_9", "F1|F1", "F2|F2", "F3|F3", "F4|F4", "F5|F5", "F6|F6", "F7|F7", "F8|F8", "F9|F9", "F10|F10", "F11|F11", "F12|F12", "Enter|Enter", "Esc|Esc", "Tab|Tab", "Space|Space", "Del|Del", "Ins|Ins", "BackSpace|BackSpace", "Left|Left", "Right|Right", "Up|Up", "Down|Down", "Home|Home", "End|End", "PageUp|PageUp", "PageDown|PageDown"]),
    ("ТипФайлаДокументаPDF|PDFDocumentFileType", &["PDF|PDF", "PDF_A_1|PDF_A_1", "PDF_A_2|PDF_A_2", "PDF_A_3|PDF_A_3"]),
    ("ТипФайлаТабличногоДокумента|SpreadsheetDocumentFileType", &["MXL|MXL", "MXL7|MXL7", "XLS95|XLS95", "XLS97|XLS97", "HTML3|HTML3", "HTML4|HTML4", "PDF_A_1|PDF_A_1", "PDF_A_2|PDF_A_2", "PDF_A_3|PDF_A_3", "XLS|XLS", "XLSX|XLSX", "ODS|ODS", "PDF|PDF", "PNG|PNG", "HTML|HTML", "HTML5|HTML5", "TXT|TXT", "ANSITXT|ANSITXT", "DOCX|DOCX"]),
    ("ТипЛинииЯчейкиТабличногоДокумента|SpreadsheetDocumentCellLineType", &["НетЛинии|None", "Сплошная|Solid", "Точечная|Dotted", "РедкийПунктир|ThinDashed", "ЧастыйПунктир|ThickDashed", "БольшойПунктир|LargeDashed", "Двойная|Double"]),
    ("ТипЗаполненияОбластиТабличногоДокумента|SpreadsheetDocumentAreaFillType", &["Текст|Text", "Параметр|Parameter", "Шаблон|Template"]),
    ("ТипРазмещенияТекстаТабличногоДокумента|SpreadsheetDocumentTextPlacementType", &["Авто|Auto", "Переносить|Wrap", "Обрезать|Cut", "Забивать|Block"]),
    ("ТипРисункаТабличногоДокумента|SpreadsheetDocumentDrawingType", &["Картинка|Picture", "Текст|Text", "Прямоугольник|Rectangle", "Овал|Oval", "Линия|Line", "Диаграмма|Chart", "ДиаграммаГанта|GanttChart", "Группа|Group", "ОбъектВстроенногоДокумента|EmbeddedObject", "Дендрограмма|Dendrogram", "ГеографическаяСхема|GeographicalSchema", "ГрафическаяСхема|GraphicalSchema", "Сводная|Pivot"]),
    ("РазмерКартинки|PictureSize", &["РеальныйРазмер|RealSize", "Растянуть|Stretch", "Пропорционально|Proportionally", "АвтоРазмер|AutoSize", "Черепица|Tile"]),
    ("ФорматКартинки|PictureFormat", &["Неизвестный|Unknown", "BMP|BMP", "GIF|GIF", "JPG|JPG", "PNG|PNG", "TIFF|TIFF", "ICO|ICO", "WMF|WMF", "EMF|EMF", "SVG|SVG"]),
    ("ТипДиаграммы|ChartType", &["Гистограмма|Column", "ГистограммаОбъемная|Column3D", "ГистограммаСНакоплением|StackedColumn", "ГистограммаСНакоплениемОбъемная|StackedColumn3D", "ГистограммаНормированная|NormalizedColumn", "ГистограммаНормированнаяОбъемная|NormalizedColumn3D", "ГистограммаГоризонтальная|Bar", "ГистограммаГоризонтальнаяОбъемная|Bar3D", "ГистограммаСНакоплениемГоризонтальная|StackedBar", "ГистограммаСНакоплениемГоризонтальнаяОбъемная|StackedBar3D", "ГистограммаНормированнаяГоризонтальная|NormalizedBar", "ГистограммаНормированнаяГоризонтальнаяОбъемная|NormalizedBar3D",
        "График|Line", "ГрафикСНакоплением|StackedLine", "ГрафикНормированный|NormalizedLine", "ГрафикПоШагам|Step", "ГрафикСОбластями|Area", "ГрафикСОбластямиИНакоплением|StackedArea", "ГрафикНормированныйСОбластями|NormalizedArea", "Круговая|Pie", "КруговаяОбъемная|Pie3D", "Измерительная|Gauge", "Биржевая|Stock", "Радарная|Radar", "РадарнаяСОбластями|AreaRadar", "Воронка|Funnel", "Водопад|Waterfall"]),
    ("ГоризонтальноеПоложение|HorizontalAlign", &["Авто|Auto", "Лево|Left", "Центр|Center", "Право|Right", "ПоШирине|Justify"]),
    ("ВертикальноеПоложение|VerticalAlign", &["Верх|Top", "Центр|Center", "Низ|Bottom"]),
    ("СостояниеФоновогоЗадания|BackgroundJobState", &["Активно|Active", "Завершено|Completed", "ЗавершеноАварийно|Failed", "Отменено|Canceled"]),
    ("ПоложениеЗаголовкаЭлементаФормы|FormItemTitleLocation", &["Авто|Auto", "Нет|None", "Лево|Left", "Право|Right", "Верх|Top", "Низ|Bottom"]),
    // no values: a thing with methods
    ("ОбработкаОшибок|ErrorProcessing", &[]),
    ("КатегорияОшибки|ErrorCategory", &["ВсеОшибки|AllErrors", "ИсключениеВызванноеИзВстроенногоЯзыка|ExceptionRaisedFromScript", "КонфликтБлокировок|LockConflict", "НарушениеПравДоступа|AccessViolation", "ОшибкаВнешнегоИсточникаДанных|ExternalDataSourceError", "ОшибкаВоВремяВыполненияВстроенногоЯзыка|ScriptRuntimeError", "ОшибкаКомпиляцииВстроенногоЯзыка|ScriptCompileError", "ОшибкаКонфигурации|ConfigurationError", "ОшибкаПринтера|PrinterError", "ОшибкаСети|NetworkError", "ОшибкаХранимыхДанных|StoredDataError", "ПрочаяОшибка|OtherError", "СеансЗавершен|SessionTerminated", "ОшибкаСеанса|SessionError", "ОшибкаРаботыСПринтером|PrinterOperationError", "ОшибкаПереходаПоНавигационнойСсылке|URLNavigationError", "ОшибкаДоступаКЛокальномуФайлу|LocalFileAccessError"]),
    ("ТипУзлаXML|XMLNodeType", &["НачалоЭлемента|StartElement", "КонецЭлемента|EndElement", "Текст|Text", "ПробельныеСимволы|Whitespace", "Комментарий|Comment", "ОбъявлениеXML|XMLDeclaration", "Атрибут|Attribute", "СекцияCDATA|CDATASection", "ИнструкцияОбработки|ProcessingInstruction", "ОпределениеТипаДокумента|DocumentTypeDefinition", "Ничего|None"]),
    ("НазначениеТипаXML|XMLTypeAssignment", &["Явное|Explicit", "Неявное|Implicit"]),
    ("СериализаторXDTO|XDTOSerializer", &[]),
    ("ТипЗначенияJSON|JSONValueType", &["Null|Null", "Булево|Boolean", "ИмяСвойства|PropertyName", "Комментарий|Comment", "КонецМассива|ArrayEnd", "КонецОбъекта|ObjectEnd", "НачалоМассива|ArrayStart", "НачалоОбъекта|ObjectStart", "Ничего|None", "Строка|String", "Число|Number"]),
    ("ФорматДатыJSON|JSONDateFormat", &["ISO|ISO", "JavaScript|JavaScript", "Microsoft|Microsoft"]),
    ("ВариантЗаписиДатыJSON|JSONDateWritingVariant", &["ЛокальнаяДата|LocalDate", "ЛокальнаяДатаСоСмещением|LocalDateWithOffset", "УниверсальнаяДата|UniversalDate"]),
    ("ПереносСтрокJSON|JSONLineBreak", &["Авто|Auto", "Нет|None", "Unix|Unix", "Windows|Windows"]),
    ("ЭкранированиеСимволовJSON|JSONCharactersEscapeMode", &["Нет|None", "СимволыВнеASCII|NotASCIISymbols", "СимволыВнеBMP|SymbolsNotInBMP"]),
];
/// The English names of a system enumeration and of its value, for XML; `t` and `v` are the Russian names.
pub fn enum_english(t: &str, v: &str) -> Option<(&'static str, &'static str)> { let e = ENUMS.iter().chain(crate::enums::MORE).find(|e| ru_en(e.0).0 == t)?; Some((ru_en(e.0).1, e.1.iter().find(|x| ru_en(x).0 == v).map(|x| ru_en(x).1)?)) }
/// Whether either name in lower case is that of a system enumeration.
pub fn enum_known(low: &str) -> bool { enum_of(low).is_some() }
/// An enumeration: its Russian name and those of its values by either in lower case.
struct Found { name: &'static str, values: HashMap<String, &'static str> }
/// `name`: the Russian one, or either in lower case.
fn enum_of(name: &str) -> Option<&'static Found> {
    static ALL: std::sync::OnceLock<HashMap<String, &'static Found>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut all = HashMap::new();
        for (e, v) in ENUMS.iter().chain(crate::enums::MORE) {
            let ((ru, en), mut values) = (ru_en(e), HashMap::new());
            for x in *v { let (r, e) = ru_en(x); for n in [r, e] { if !n.is_empty() { values.entry(n.to_lowercase()).or_insert(r); } } }
            let f: &Found = Box::leak(Box::new(Found { name: ru, values }));
            for n in [ru.to_string(), ru.to_lowercase(), en.to_lowercase()] { if !n.is_empty() { all.entry(n).or_insert(f); } }
        }
        all
    }).get(name).copied()
}
fn ru_en(s: &'static str) -> (&'static str, &'static str) { s.split_once('|').unwrap_or((s, "")) }
fn values(t: &str) -> Option<&'static [&'static str]> { ENUMS.iter().find(|x| ru_en(x.0).0 == t).map(|x| x.1) }
/// Collections of looks: any name of the configuration is good.
const LOOKS: [(&str, &str, &str); 4] = [("WebЦвета", "webцвета", "webcolors"), ("ЦветаСтиля", "цветастиля", "stylecolors"), ("ШрифтыСтиля", "шрифтыстиля", "stylefonts"), ("БиблиотекаКартинок", "библиотекакартинок", "picturelib")];
pub fn enum_free(t: &str) -> bool { LOOKS.iter().any(|x| x.0 == t) }
pub fn global(low: &str) -> Option<Value> {
    if let Some(x) = LOOKS.iter().find(|x| x.1 == low || x.2 == low) { return Some(Value::obj(Obj::SysEnum(x.0.into()))); }
    if let Some(e) = enum_of(low) { return Some(Value::obj(Obj::SysEnum(e.name.into()))); }
    match low {
        "метаданные" | "metadata" => Some(crate::metadata::value("")),
        "файловыепотоки" | "filestreams" => Some(Value::obj(Obj::Wire(Box::new(crate::wire::Thing::Files)))),
        "фоновыезадания" | "backgroundjobs" => Some(Value::obj(Obj::Job(crate::jobs::Thing::Jobs))),
        "регламентныезадания" | "scheduledjobs" => Some(Value::obj(Obj::Job(crate::jobs::Thing::Regulars))),
        "символы" | "chars" => {
            let s = RefCell::new(vec![]);
            for (n, c) in [("ПС", "\n"), ("LF", "\n"), ("ВК", "\r"), ("CR", "\r"), ("Таб", "\t"), ("Tab", "\t"), ("ВТаб", "\u{b}"), ("VTab", "\u{b}"), ("ПФ", "\u{c}"), ("FF", "\u{c}"), ("НПП", "\u{a0}"), ("NBSp", "\u{a0}")] { let _ = struct_put(&s, n, Value::str(c)); }
            Some(Value::obj(Obj::Struct(s)))
        }
        _ => None,
    }
}
/// The Russian name of a value.
pub fn enum_value(t: &str, low: &str) -> Option<&'static str> { enum_of(t)?.values.get(low).copied() }
/// A value of a system enumeration by its place, for `Для Каждого`; `t` is the Russian name.
pub fn enum_nth(t: &str, i: usize) -> Option<&'static str> { ENUMS.iter().chain(crate::enums::MORE).find(|e| ru_en(e.0).0 == t)?.1.get(i).map(|x| ru_en(x).0) }

/// The Russian names of an enumeration and its value by either names in lower case.
pub fn enum_en(t: &str, v: &str) -> Option<(&'static str, &'static str)> { let e = enum_of(t)?; Some((e.name, e.values.get(v)?)) }

/// Enumerations the database keeps, as the number of the value.
const KEPT: [&str; 3] = ["ВидДвиженияНакопления", "ВидДвиженияБухгалтерии", "ВидСчета"];
pub fn enum_index(t: &str, v: &str) -> Option<usize> { if !KEPT.contains(&t) { return None; } values(t)?.iter().position(|x| ru_en(x).0 == v) }
pub fn enum_at(t: &str, n: rust_decimal::Decimal) -> Option<&'static str> { values(t)?.get(usize::try_from(n).ok()?).map(|v| ru_en(v).0) }
pub fn kept(low: &str) -> Option<&'static str> { let e = enum_of(low)?; KEPT.into_iter().find(|k| *k == e.name) }

/// What the first parameter of a constructor holds, fixed or not.
fn inner(a: &[Value]) -> Option<&Obj> { match a.first()? { Value::Obj(o) => Some(match &**o { Obj::Fixed(x) => x, x => x }), _ => None } }
/// A thing that is only its properties: `ПараметрыЗаписиJSON`.
pub(crate) fn props(kind: &'static str, v: Vec<(&str, Value)>) -> Res<Value> { let s = RefCell::new(vec![]); for (n, v) in v { struct_put(&s, n, v)? } Ok(Value::obj(Obj::Props(kind, Rc::new(Obj::Struct(s))))) }
/// English names of such properties.
const PROPS: &[(&str, &str)] = &[("osversion", "версияос"), ("appversion", "версияприложения"), ("clientid", "идентификаторклиента"), ("useragentinformation", "информацияпрограммыпросмотра"), ("ram", "оперативнаяпамять"), ("processor", "процессор"), ("platformtype", "типплатформы"), ("applicationvariant", "вариантприложения"),
    ("use", "использование"), ("usedescription", "описаниеиспользования"), ("object", "объект"), ("logfields", "полярегистрации"), ("accessfields", "полядоступа"),
    ("newlines", "переносстрок"), ("paddingsymbols", "символыотступа"), ("usedoublequotes", "использоватьдвойныекавычки"), ("escapecharacters", "экранированиесимволов"), ("escapeanglebrackets", "экранироватьугловыескобки"), ("escapelineterminators", "экранироватьразделителистрок"), ("escapeampersand", "экранироватьамперсанд"),
    ("escapesinglequotes", "экранироватьодинарныекавычки"), ("escapeslash", "экранироватьслеш"), ("dateserializationformat", "форматсериализациидаты"), ("datewritingvariant", "вариантзаписидаты"), ("serializearraysasobjects", "сериализовыватьмассивыкакобъекты"), ("encoding", "кодировка"), ("version", "версия"), ("indent", "отступ")];
pub(crate) fn prop_ru(low: &str) -> &str { PROPS.iter().find(|p| p.0 == low).map_or(low, |p| p.1) }
/// The names a property of `СообщениеПользователю` has.
pub(crate) fn say_ru(low: &str) -> &str { match low { "text" => "текст", "field" => "поле", "datakey" => "ключданных", "datapath" => "путькданным", "targetid" => "идентификаторназначения", x => x } }
impl Interp {
    /// Shows a message; with a field, a window may lead to it.
    pub(crate) fn say(&self, text: String, mark: Option<Mark>) {
        if let Some(d) = &self.debug { d.say(&text); }
        self.messages.borrow_mut().push(text);
        if let Some(j) = &self.jobs.me { j.tell(&self.messages) } else if let Some(m) = mark { self.marks.borrow_mut().push(m) }
    }
    pub(crate) fn create(&self, low: &str, a: &[Value]) -> Res {
        self.guard(low, a)?;
        if matches!(low, "блокировкасеансов" | "sessionslock") { return crate::modes::new_block() }
        // what is made most often
        match (low, a) {
            ("массив" | "array", []) => return Ok(Value::obj(Obj::Array(Default::default()))),
            ("структура" | "structure", []) => return Ok(Value::obj(Obj::Struct(Default::default()))),
            ("структура" | "structure", [Value::Str(k), rest @ ..]) => if let Some(names) = crate::quick::shape(k) {
                let v = names.iter().enumerate().map(|(i, n)| Named { name: n.name.clone(), low: n.low.clone(), value: crate::jobs::given(rest, i).cloned().unwrap_or(Value::Undefined) }).collect();
                return Ok(Value::obj(Obj::Struct(RefCell::new(v))))
            },
            ("соответствие" | "map", []) => return Ok(Value::obj(Obj::Map(Default::default()))),
            _ => {}
        }
        if let Some(v) = crate::sheet::new_look(self, low, a)? { return Ok(v); }
        if let Some(v) = self.new_part(low, a)? { return Ok(v); }
        if let Some(v) = self.json_new(low, a)? { return Ok(v); }
        if let Some(v) = self.wire_new(low, a)? { return Ok(v) }
        if let Some(v) = crate::typing::new_qualifiers(low, a)? { return Ok(v); }
        if let Some(v) = crate::plain::new(low, a)? { return Ok(v); }
        if matches!(low, "диаграмма" | "chart") { return Ok(crate::board::new()) }
        if matches!(low, "генераторслучайныхпаролей" | "randompasswordgenerator") { return Ok(Value::obj(Obj::Own(crate::own::Own::Passwords))) }
        Ok(Value::obj(match low {
            "типданныхxml" | "xmldatatype" => return crate::pieces::new_type(&self.text(a.first().ok_or("Недостаточно фактических параметров")?)?, &self.text(a.get(1).ok_or("Недостаточно фактических параметров")?)?),
            "фиксированныймассив" | "fixedarray" | "фиксированнаяструктура" | "fixedstructure" | "фиксированноесоответствие" | "fixedmap" => {
                let v = self.create(match low { "фиксированныймассив" | "fixedarray" => "массив", "фиксированнаяструктура" | "fixedstructure" => "структура", _ => "соответствие" }, a)?;
                let Value::Obj(v) = v else { return Err("Неверные параметры".into()) };
                Obj::Fixed(v)
            }
            // of a fixed one, or of another: a copy
            "массив" | "array" if matches!(inner(a), Some(Obj::Array(_))) => { let Some(Obj::Array(x)) = inner(a) else { return Err("Нужен массив".into()) }; Obj::Array(x.clone()) }
            "структура" | "structure" if matches!(inner(a), Some(Obj::Struct(_))) => { let s = RefCell::new(vec![]); if let Some(Obj::Struct(x)) = inner(a) { for n in x.borrow().iter() { struct_put(&s, &n.name, n.value.clone())? } } Obj::Struct(s) }
            "соответствие" | "map" if matches!(inner(a), Some(Obj::Map(_))) => { let mut m = MapObj::default(); if let Some(Obj::Map(x)) = inner(a) { for (k, v) in x.borrow().items.iter().flatten() { crate::interp::map_put(&mut m, k.clone(), v.clone()) } } Obj::Map(RefCell::new(m)) }
            "сообщениепользователю" | "usermessage" => {
                let s = RefCell::new(vec![]);
                for n in ["Текст", "Поле", "ПутьКДанным"] { struct_put(&s, n, Value::str(""))?; }
                for n in ["КлючДанных", "ИдентификаторНазначения"] { struct_put(&s, n, Value::Undefined)?; }
                Obj::Say(Rc::new(Obj::Struct(s)))
            }
            "информацияобошибке" | "errorinfo" => self.error_new(a)?,
            "массив" | "array" => Obj::Array(RefCell::new(match a.first() { Some(n) => vec![Value::Undefined; idx(n)?], None => vec![] })),
            "структура" | "structure" => {
                let s = RefCell::new(vec![]);
                if let Some(k) = a.first() {
                    let k = self.text(k)?;
                    for (i, n) in k.split(',').map(str::trim).filter(|n| !n.is_empty()).enumerate() { struct_put(&s, n, crate::jobs::given(a, i + 1).cloned().unwrap_or(Value::Undefined))?; }
                }
                Obj::Struct(s)
            }
            // a text with marks of links, as a form keeps it in its title
            "форматированнаястрока" | "formattedstring" => {
                let mut t = String::new();
                match a.first() { Some(Value::Obj(x)) if matches!(&**x, Obj::Array(_)) => { let mut n = 0; while let Some(v) = self.nth(&a[0], n)? { t += &self.text(&v)?; n += 1 } } _ if matches!(a.get(1), Some(Value::Str(_))) => for v in a { t += &self.text(v)? }, Some(v) => t = self.text(v)?, None => {} }
                return Ok(Value::str(&match a.get(4) { Some(Value::Str(u)) if !u.trim().is_empty() && !matches!(a.get(1), Some(Value::Str(_))) => format!("<link {u}>{t}</>"), _ => t }))
            }
            "таблицазначений" | "valuetable" => Obj::Table(Table::default()),
            "деревозначений" | "valuetree" => crate::tree::new_tree(vec![]),
            "блокировкаданных" | "datalock" => Obj::Locks(Default::default()),
            "уникальныйидентификатор" | "uuid" => return Ok(value::uuid(&match a.first() { None => crate::db::new_id(), Some(v) => crate::meta::uuid(self.text(v)?.trim()).ok_or("Неверный формат уникального идентификатора")? })),
            "диапазон" | "range" => { let v = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted")).cloned().unwrap_or(Value::Undefined); Obj::Range(v(0), v(1)) }
            "описаниетипов" | "typedescription" => Obj::Types(self.types(a)?),
            "описаниенастроек" | "settingsdescription" => crate::settings::description(),
            "списокзначений" | "valuelist" => Obj::Choice(crate::form::choice_table()),
            "полекомпоновкиданных" | "datacompositionfield" => return Ok(Value::Sys("ПолеКомпоновкиДанных".into(), self.text(a.first().unwrap_or(&Value::Undefined))?.into())),
            "описаниеоповещения" | "notifydescription" | "callbackdescription" => Obj::Notify { method: self.text(a.first().unwrap_or(&Value::Undefined))?.to_lowercase().into(), target: a.get(1).cloned().unwrap_or(Value::Undefined), extra: a.get(2).cloned().unwrap_or(Value::Undefined), fault: Box::new((a.get(3).map_or(Ok(String::new()), |v| self.text(v))?.to_lowercase(), a.get(4).cloned().unwrap_or(Value::Undefined))) },
            "реквизитформы" | "formattribute" => { let s = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted")).map_or(Ok(String::new()), |v| self.text(v)); Obj::NewAttr { name: s(0)?, ty: match a.get(1) { Some(Value::Obj(o)) => match &**o { Obj::Types(t) => Box::new(t.clone()), _ => return Err("РеквизитФормы: нужно ОписаниеТипов".into()) }, _ => return Err("РеквизитФормы: нужно ОписаниеТипов".into()) }, path: s(2)?, title: s(3)? } }
            "табличныйдокумент" | "spreadsheetdocument" => Obj::Sheet(Default::default()),
            // a file, binary data, or nothing
            "картинка" | "picture" => Obj::Picture(match a.first() { None | Some(Value::Undefined) => None, Some(Value::Obj(o)) => match &**o { Obj::Bytes(b) => Some(Rc::new(crate::picture::Image::new((**b).clone())?)), Obj::Picture(p) => p.clone(), _ => return Err("Картинка: нужно имя файла или двоичные данные".into()) }, Some(v) => Some(Rc::new(crate::picture::Image::read(std::path::Path::new(&self.text(v)?))?)) }),
            "двоичныеданные" | "binarydata" => { let p = self.text(a.first().ok_or("ДвоичныеДанные: нужно имя файла")?)?; crate::allow::read(&p)?; Obj::Bytes(Rc::new(std::fs::read(&p).map_err(|e| format!("{p}: {e}"))?)) }
            "текстовыйдокумент" | "textdocument" => Obj::Text(Default::default()),
            // how much to pack: our packing has one degree
            "сжатиеданных" | "deflation" => return Ok(Value::Sys("СжатиеДанных".into(), "Сжатие".into())),
            "хранилищезначения" | "valuestorage" => { let given = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted")); Obj::Store(Rc::new(self.store_new(given(0).unwrap_or(&Value::Undefined), given(1).is_some())?)) }
            "файл" | "file" => self.file_new(a)?, "чтениетекста" | "textreader" => self.reader_new(a)?, "записьтекста" | "textwriter" => self.writer_new(a)?, "последовательныйпорт" | "serialport" => self.port_new(a)?,
            "системнаяинформация" | "systeminfo" => return crate::system::info(),
            "использованиесобытияжурналарегистрации" | "eventlogeventuse" => return props("ИспользованиеСобытияЖурналаРегистрации", vec![("Использование", Value::Bool(false)), ("ОписаниеИспользования", Value::Undefined)]),
            "описаниеиспользованиясобытиядоступжурналарегистрации" | "eventlogaccesseventusedescription" => return self.event_use_new(a),
            "принтерчеков" | "receiptprinter" => self.receipt_new(a)?,
            "принтерэтикеток" | "labelprinter" => self.label_new(a)?,
            "соответствие" | "map" => Obj::Map(Default::default()),
            "моментвремени" | "pointintime" => { let Some(Value::Date(d)) = a.first() else { return Err("МоментВремени: нужна дата".into()) }; Obj::Moment(*d, a.get(1).cloned().unwrap_or(Value::Undefined)) }
            "граница" | "boundary" => Obj::Bound(a.first().cloned().ok_or("Граница: нужно значение")?, !matches!(a.get(1), Some(Value::Sys(_, v)) if &**v == "Исключая")),
            "расписаниерегламентногозадания" | "jobschedule" => return Ok(crate::schedule::new_schedule()),
            "запрос" | "query" => Obj::Query { text: RefCell::new(match a.first() { Some(t) => self.text(t)?.into(), None => "".into() }), params: Rc::new(Obj::Struct(Default::default())), temps: Default::default() },
            "менеджервременныхтаблиц" | "temptablesmanager" => Obj::Temps(crate::query::TempSet::new(&self.temps.gone)),
            "генераторслучайныхчисел" | "randomnumbergenerator" => Obj::Random(Cell::new(match a.first() { Some(n) => secs(n)? as u64, None => value::now() as u64 })),
            "удалениеобъекта" | "objectdeletion" => match a.first() { Some(r @ Value::Ref(..)) => Obj::Deletion(r.clone()), _ => return Err("УдалениеОбъекта: нужна ссылка".into()) },
            "параметрызаписиxml" | "xmlwritersettings" => { let or = |i: usize, d: Value| a.get(i).filter(|v| !matches!(v, Value::Undefined) && !matches!(v, Value::Sys(x, _) if &**x == "\0omitted")).cloned().unwrap_or(d); return props("ПараметрыЗаписиXML", vec![("Кодировка", or(0, Value::str("UTF-8"))), ("Версия", or(1, Value::str("1.0"))), ("Отступ", or(2, Value::Bool(true)))]) }
            "записьxml" | "xmlwriter" => Obj::XmlWriter(Default::default()),
            "графическаясхема" | "graphicalschema" => return Ok(crate::route_value::plan(None, None)),
            "записьfastinfoset" | "fastinfosetwriter" => Obj::XmlWriter(Box::new(RefCell::new(crate::xml::Writer::of_dense()))),
            "чтениеfastinfoset" | "fastinfosetreader" => Obj::XmlReader(Box::new(RefCell::new(crate::xml::Reader::of_dense()))),
            "чтениеxml" | "xmlreader" => Obj::XmlReader(Default::default()),
            "записьсообщенияобмена" | "exchangemessagewriter" => Obj::MsgWriter(RefCell::new(crate::exchange::MsgWriter::new())),
            "чтениесообщенияобмена" | "exchangemessagereader" => Obj::MsgReader(RefCell::new(crate::exchange::MsgReader::new())),
            _ => return Err("Тип не определен или пока не поддерживается".into()),
        }))
    }
    /// `ТипЗнч`
    pub(crate) fn type_of(&self, v: &Value) -> Value {
        Value::Type(match v {
            Value::Undefined => "неопределено".into(), Value::Null => "null".into(), Value::Bool(_) => "булево".into(), Value::Num(_) => "число".into(), Value::Str(_) => "строка".into(),
            Value::Date(_) => "дата".into(), Value::Type(_) => "тип".into(), Value::Sys(t, p) if &**t == crate::metadata::META && p.is_empty() => "объектметаданныхконфигурация".into(), Value::Sys(t, _) => t.to_lowercase(),
            Value::Ref(m, _) => self.of_object(*m, "ссылка"),
            Value::Obj(o) => if let Some(t) = self.type_at_client(o) { t.into() } else { match &**o { Obj::Data(d) => self.of_object(d.meta, if self.cfg.objects[d.meta].kind == Kind::Constant { "менеджерзначения" } else { "объект" }), Obj::RecordSet(s) if s.tab.is_none() => self.of_object(s.meta, "наборзаписей"), Obj::Manager(m) => self.of_object(*m, "менеджер"), Obj::Own(crate::own::Own::RecordKey(m, _)) => self.of_object(*m, "ключзаписи"), o => o.type_name().to_lowercase() } },
        }.into())
    }
    /// The types of a description as `Тип()` names them.
    pub(crate) fn type_names(&self, t: &Ty) -> Vec<String> {
        let simple = [(t.num.is_some(), "число"), (t.str.is_some(), "строка"), (t.date, "дата"), (t.boolean, "булево"), (t.store, "хранилищезначения")];
        simple.into_iter().filter(|x| x.0).map(|x| x.1.to_string()).chain(t.refs.iter().map(|m| self.of_object(*m, "ссылка"))).chain(t.fine.others().iter().cloned()).collect()
    }
    /// `СправочникОбъект.Товары` in lower case.
    fn of_object(&self, m: usize, what: &str) -> String { let o = &self.cfg.objects[m]; format!("{}{what}.{}", crate::fast::low(o.word()), o.low.rsplit('.').next().unwrap_or("")) }
    pub(crate) fn builtin(&self, low: &str, a: &mut [Value]) -> Option<Res> {
        let omitted = |v: &Value| matches!(v, Value::Sys(x, _) if &**x == "\0omitted");
        let arg = |i: usize| a.get(i).filter(|v| !omitted(v));
        let need = |i: usize| arg(i).cloned().ok_or_else(|| Exc::from("Недостаточно фактических параметров"));
        let s = |i: usize| need(i).and_then(|v| self.text(&v));
        let n = |i: usize| need(i).and_then(|v| num(&v));
        let d = |i: usize| match need(i)? { Value::Date(d) => Ok(d), v => match crate::dcs::start_date(&v) { Some(d) => Ok(d), None => Err(Exc::from("Неверный тип параметра: нужна дата")) } };
        let int = |i: usize, z: i64| arg(i).map_or(Ok(z), secs);
        let date = |x: Option<i64>| x.map(Value::Date).ok_or_else(|| Exc::from("Преобразование значения к типу Дата не может быть выполнено"));
        let start = |p: &str| -> Res { date(value::trunc(d(0)?, p)) };
        let end = |p: &str| -> Res { date(value::next_period(d(0)?, p).map(|x| x - 1)) };
        let part = |f: fn((i64, i64, i64, i64, i64, i64)) -> i64| -> Res { Ok(Value::int(f(value::split_date(d(0)?)))) };
        let r = (|| -> Option<Res> {
            Some(match low {
                "сообщить" | "message" => s(0).map(|t| { self.say(t, None); Value::Undefined }),
                "строка" | "string" => s(0).map(|t| Value::str(&t)),
                "число" | "number" => n(0).map(Value::Num),
                "булево" | "boolean" => need(0).and_then(|v| match &v { Value::Str(t) if matches!(t.to_lowercase().as_str(), "истина" | "true" | "да") => Ok(true), Value::Str(t) if matches!(t.to_lowercase().as_str(), "ложь" | "false" | "нет") => Ok(false), v => truth(v) }).map(Value::Bool),
                "дата" | "date" => if a.len() >= 3 {
                    (|| { let mut p = [0i64; 6]; for (i, x) in p.iter_mut().enumerate() { *x = int(i, 0)?; } date(value::parse_date(&format!("{:04}{:02}{:02}{:02}{:02}{:02}", p[0], p[1], p[2], p[3], p[4], p[5]))) })()
                } else { need(0).and_then(|v| match v { Value::Date(d) => Ok(Value::Date(d)), // a date as it is said in Russian is read, too
                    v => { let t = self.text(&v)?; date(value::parse_date(&t).or_else(|| if t.contains('.') { crate::ui::typed_date(t.trim()) } else { None })) } }) },
                "тип" | "type" => s(0).map(|t| Value::Type(crate::metadata::type_name(&t).into())),
                "получитьнавигационнуюссылку" | "geturl" => match need(0) {
                    Ok(v) => arg(1).map_or(Ok(String::new()), |x| self.text(x)).and_then(|f| self.link_of(&v, &f)).map(|t| Value::str(&t)), Err(x) => Err(x),
                },
                "xmlтип" | "xmltype" | "xmlтипзнч" | "xmltypeof" | "изxmlтипа" | "fromxmltype" | "разделитьфайл" | "splitfile" | "объединитьфайлы" | "mergefiles" | "показатьвыборизменю" | "showchoosefrommenu" | "показатьвыборизсписка" | "showchoosefromlist" => self.pieces(low, a),
                "записатьxml" | "writexml" | "прочитатьxml" | "readxml" | "возможностьчтенияxml" | "canreadxml" | "xmlстрока" | "xmlstring" | "xmlзначение" | "xmlvalue" => return self.xdto_call(low, a).transpose(),
                "получитьконтрольнуюсуммуконфигурации" => self.checksum(None),
                "получитьконтрольнуюсуммурасширенияконфигурации" => need(0).and_then(|v| self.checksum(Some(&v))),
                "создатьфабрикуxdto" | "createxdtofactory" => self.xdto_made(a),
                "получитьобщиймакет" | "getcommontemplate" => match need(0) { Ok(Value::Sys(k, p)) if &*k == crate::metadata::META => self.template(None, p.rsplit('.').next().unwrap_or("")), Ok(v) => self.text(&v).and_then(|t| self.template(None, &t)), Err(x) => Err(x) },
                "типзнч" | "typeof" => need(0).map(|v| self.type_of(&v)),
                "значениезаполнено" | "valueisfilled" => need(0).map(|v| Value::Bool(match &v {
                    Value::Undefined | Value::Null => false, Value::Str(s) => !s.trim().is_empty(), Value::Num(n) => !n.is_zero(), Value::Date(d) => *d != 0, Value::Ref(_, i) => *i != [0; 16], Value::Sys(k, x) if &**k == "УникальныйИдентификатор" => x.chars().any(|c| !matches!(c, '0' | '-')),
                    Value::Obj(o) => match match &**o { Obj::Fixed(x) => x, x => x } { Obj::Array(a) => !a.borrow().is_empty(), Obj::Struct(s) => !s.borrow().is_empty(), Obj::Map(m) => !m.borrow().index.is_empty(), Obj::Table(_) | Obj::Choice(_) | Obj::Branch(_) | Obj::RecordSet(_) => matches!(self.call_method(&v, "Количество", vec![]), Ok(Value::Num(n)) if !n.is_zero()), _ => true }, _ => true })),
                "окр" | "round" => (|| {
                    let digits = int(1, 0)? as i32;
                    let is_down = arg(2).is_some_and(value::is_half_down);
                    Ok(Value::Num(if is_down { value::round_half_down(n(0)?, digits) } else { value::round(n(0)?, digits) }))
                })(),
                "цел" | "int" => n(0).map(|x| Value::Num(x.trunc())),
                "макс" | "max" | "мин" | "min" => (|| {
                    let mut r = need(0)?;
                    for i in 1..a.len() { let v = need(i)?; let more = match (&v, &r) { (Value::Date(a), Value::Date(b)) => a > b, (a, b) => num(a)? > num(b)? }; if more == matches!(low, "макс" | "max") { r = v; } }
                    Ok(r)
                })(),
                "стрдлина" | "strlen" => s(0).map(|t| Value::int(t.chars().count() as i64)),
                "сокрлп" | "trimall" => s(0).map(|t| Value::str(t.trim())),
                "сокрл" | "triml" => s(0).map(|t| Value::str(t.trim_start())),
                "сокрп" | "trimr" => s(0).map(|t| Value::str(t.trim_end())),
                "врег" | "upper" => s(0).map(|t| Value::str(&t.to_uppercase())),
                "нрег" | "lower" => s(0).map(|t| Value::str(&t.to_lowercase())),
                "лев" | "left" => (|| Ok(Value::str(&s(0)?.chars().take(int(1, 0)?.max(0) as usize).collect::<String>())))(),
                "прав" | "right" => (|| { let t: Vec<char> = s(0)?.chars().collect(); Ok(Value::str(&t[t.len().saturating_sub(int(1, 0)?.max(0) as usize)..].iter().collect::<String>())) })(),
                "сред" | "mid" => (|| Ok(Value::str(&s(0)?.chars().skip((int(1, 1)?.max(1) - 1) as usize).take(int(2, i64::from(u32::MAX))?.max(0) as usize).collect::<String>())))(),
                "стрнайти" | "strfind" if a.len() == 2 => (|| { let t = s(0)?; Ok(Value::int(t.find(&s(1)?).map_or(0, |b| t[..b].chars().count() as i64 + 1))) })(),
                "стрзаменить" | "strreplace" => (|| { let f = s(1)?; if f.is_empty() { return need(0); } Ok(Value::str(&s(0)?.replace(&f, &s(2)?))) })(),
                "стрначинаетсяс" | "strstartswith" => (|| Ok(Value::Bool(s(0)?.starts_with(&s(1)?))))(),
                "стрзаканчиваетсяна" | "strendswith" => (|| Ok(Value::Bool(s(0)?.ends_with(&s(1)?))))(),
                "пустаястрока" | "isblankstring" => s(0).map(|t| Value::Bool(t.trim().is_empty())),
                "символ" | "char" => (|| Ok(Value::str(&char::from_u32(int(0, 0)? as u32).ok_or("Неверный код символа")?.to_string())))(),
                "кодсимвола" | "charcode" => (|| Ok(Value::int(s(0)?.chars().nth(int(1, 1)?.max(1) as usize - 1).map_or(-1, |c| c as i64))))(),
                "стрразделить" | "strsplit" => (|| {
                    let (t, sep) = (s(0)?, s(1)?);
                    let blanks = arg(2).map_or(Ok(true), truth)?;
                    Ok(Value::obj(Obj::Array(RefCell::new(t.split(|c| sep.contains(c)).filter(|x| blanks || !x.is_empty()).map(Value::str).collect()))))
                })(),
                "стрсоединить" | "strconcat" => (|| {
                    let Some(Obj::Array(x)) = inner(&a[..]) else { return Err("Нужен массив".into()) };
                    let t: Vec<String> = x.borrow().iter().map(|v| self.text(v)).collect::<Res<_>>()?;
                    Ok(Value::str(&t.join(&arg(1).map_or(Ok(String::new()), |v| self.text(v))?)))
                })(),
                "стршаблон" | "strtemplate" => (|| {
                    let t: Vec<char> = s(0)?.chars().collect();
                    let (mut o, mut i) = (String::new(), 0);
                    while i < t.len() {
                        if t[i] == '%' {
                            if t.get(i + 1) == Some(&'%') { o.push('%'); i += 2; continue; }
                            let par = t.get(i + 1) == Some(&'(');
                            let mut j = i + 1 + par as usize;
                            let b = j;
                            while j < t.len() && t[j].is_ascii_digit() && (par || j == b) { j += 1; }
                            let k: usize = t[b..j].iter().collect::<String>().parse().map_err(|_| Exc::from("Неверный шаблон"))?;
                            if k > 0 && k < a.len() { o.push_str(&s(k)?); }
                            i = j + par as usize;
                        } else { o.push(t[i]); i += 1; }
                    }
                    Ok(Value::str(&o))
                })(),
                "имяпользователя" | "username" => Ok(Value::str(&self.user_name())),
                "полноеимяпользователя" | "userfullname" => Ok(Value::str(&self.access.user.borrow().as_ref().map(|u| u.full.clone()).unwrap_or_default())),
                "имякомпьютера" | "computername" => Ok(Value::str(&crate::sessions::computer())),
                "текущаядата" | "currentdate" => Ok(Value::Date(value::now())),
                "год" | "year" => part(|x| x.0), "месяц" | "month" => part(|x| x.1), "день" | "day" => part(|x| x.2),
                "час" | "hour" => part(|x| x.3), "минута" | "minute" => part(|x| x.4), "секунда" | "second" => part(|x| x.5),
                "деньнедели" | "weekday" => d(0).map(|t| Value::int(t.div_euclid(86400).rem_euclid(7) + 1)),
                "добавитьмесяц" | "addmonth" => (|| Ok(Value::Date(value::add_month(d(0)?, int(1, 0)?))))(),
                "началодня" | "begofday" => start("день"), "началомесяца" | "begofmonth" => start("месяц"), "началогода" | "begofyear" => start("год"),
                "началоквартала" | "begofquarter" => start("квартал"), "началонедели" | "begofweek" => start("неделя"), "началочаса" | "begofhour" => start("час"),
                "конецдня" | "endofday" => end("день"), "конецмесяца" | "endofmonth" => end("месяц"), "конецгода" | "endofyear" => end("год"),
                "конецквартала" | "endofquarter" => end("квартал"), "конецнедели" | "endofweek" => end("неделя"),
                "формат" | "format" => (|| self.format(&need(0)?, &s(1)?))(),
                "начатьтранзакцию" | "begintransaction" => (|| { let (k, _) = self.trans.get(); if k == 0 { self.db.begin()?; } self.trans.set((k + 1, false)); Ok(Value::Undefined) })(),
                "зафиксироватьтранзакцию" | "committransaction" => (|| match self.trans.get() {
                    (0, _) => Err("Транзакция не активна".into()),
                    (1, false) => { self.trans.set((0, false)); self.db.commit()?; Ok(Value::Undefined) }
                    (_, true) => Err("В данной транзакции уже происходили ошибки".into()),
                    (k, _) => { self.trans.set((k - 1, false)); Ok(Value::Undefined) }
                })(),
                "отменитьтранзакцию" | "rollbacktransaction" => (|| match self.trans.get().0 {
                    0 => Err("Транзакция не активна".into()),
                    1 => { self.db.rollback()?; self.trans.set((0, false)); Ok(Value::Undefined) }
                    k => { self.trans.set((k - 1, true)); Ok(Value::Undefined) }
                })(),
                "текущийязык" | "currentlanguage" => (|| { let l = self.lang(); Ok(match crate::metadata::language(&self.cfg.root, &l) { Some(n) => crate::metadata::value(&format!("Язык.{n}")), None => { let s = RefCell::new(vec![]); for n in ["Имя", "Name", "КодЯзыка", "LanguageCode"] { struct_put(&s, n, Value::str(&l))?; } Value::obj(Obj::Struct(s)) } }) })(),
                "текущийкодлокализации" | "currentlocalecode" => Ok(Value::str(&self.lang())),
                "текущаяуниверсальнаядата" | "currentuniversaldate" => Ok(Value::Date(crate::zones::now_universal())),
                "транзакцияактивна" | "transactionactive" => Ok(Value::Bool(self.trans.get().0 > 0)),
                "получитьфункциональнуюопцию" | "getfunctionaloption" => (|| {
                    let n = s(0)?;
                    match self.cfg.options.get(&n.to_lowercase()) {
                        None => Err(format!("Функциональная опция «{n}» не найдена").into()),
                        Some(Some(c)) => self.option(&n.to_lowercase(), *c),
                        Some(None) => self.option_of(&n, arg(1)),
                    }
                })(),
                "заполнитьзначениясвойств" | "fillpropertyvalues" => (|| { self.fill(&need(0)?, &need(1)?, arg(2).map(|v| self.text(v)).transpose()?, arg(3).map(|v| self.text(v)).transpose()?)?; Ok(Value::Undefined) })(),
                _ => return self.word_call(low, a).or_else(|| self.error_text(low, a)).or_else(|| self.json_call(low, a)).or_else(|| self.regex_call(low, a)).or_else(|| self.uses_call(low, a)).or_else(|| self.holds_call(low, a)).or_else(|| self.storage_call(low, a)).or_else(|| self.journal_call(low, a)).or_else(|| self.system_call(low, a)).or_else(|| self.modes_call(low, a)).or_else(|| self.launch_call(low, a)).or_else(|| self.inner_call(low, a)).or_else(|| self.plural_call(low, a)),
            })
        })();
        r
    }
    pub fn format(&self, v: &Value, f: &str) -> Res {
        // a sign in quotes does not end a part
        let mut quote = None;
        let parts = f.split(|c: char| match quote { None if matches!(c, '\'' | '"') => { quote = Some(c); false } None => c == ';', Some(q) => { if q == c { quote = None } false } });
        // a key nobody knows changes nothing, as on the platform
        let opts: Vec<(String, String)> = parts.filter_map(|p| p.split_once('=')).map(|(k, v)| (k.trim().to_lowercase(), { let v = v.trim(); ['\'', '"'].iter().find_map(|q| v.strip_prefix(*q)?.strip_suffix(*q).filter(|v| !v.contains(*q))).unwrap_or(v).to_string() })).collect();
        let o = |k: &[&str]| opts.iter().find(|x| k.contains(&x.0.as_str())).map(|x| x.1.as_str());
        let lang = o(&["л", "l"]);
        let l = crate::langs::of(lang.unwrap_or(&self.lang()));
        Ok(Value::str(&match v {
            Value::Num(n) => {
                // thousands or millions instead of units; a minus the other way
                let n = &match o(&["чс", "ns"]).map(|x| x.parse::<i32>().ok().filter(|k| k.abs() <= 12).ok_or("Формат: неверный сдвиг разрядов")).transpose()? { None => *n, Some(k) if k >= 0 => *n / rust_decimal::Decimal::from(10u64.pow(k as u32)), Some(k) => *n * rust_decimal::Decimal::from(10u64.pow(-k as u32)) };
                if n.is_zero() { match o(&["чн", "nz"]) { None => return Ok(Value::str("")), Some("") => {} , Some(z) => return Ok(Value::str(z)) } }
                let group = if o(&["чг", "ng"]) == Some("0") || o(&["чг", "ng"]) == Some("") { "" } else { o(&["чрг", "ngs"]).unwrap_or(if lang.is_some() { l.group } else { "\u{a0}" }) };
                let digits = o(&["чдц", "nfd"]).and_then(|x| x.parse().ok());
                let point = o(&["чрд", "nds"]).unwrap_or(if lang.is_some() { l.point } else { "," });
                // `ЧВН`: zeros in front up to the whole length
                let zeros = o(&["чвн", "nlz"]).and(o(&["чц", "nd"])).and_then(|x| x.parse::<usize>().ok()).map_or(0, |x| x.min(38).saturating_sub(digits.unwrap_or(0) as usize));
                let show = |n: rust_decimal::Decimal| {
                    if zeros == 0 { return value::num_text(n, digits, group, point) }
                    let t = value::num_text(n.abs(), digits, "", "\0");
                    let (whole, part) = t.split_once('\0').map_or((&t[..], String::new()), |(w, p)| (w, format!("{point}{p}")));
                    let whole = format!("{whole:0>zeros$}");
                    let mut t = String::from(if n.is_sign_negative() && !n.is_zero() { "-" } else { "" });
                    for (k, c) in whole.chars().enumerate() { if k > 0 && (whole.len() - k) % 3 == 0 { t.push_str(group) } t.push(c) }
                    t + &part
                };
                let t = match o(&["чо", "nn"]) {
                    Some(k) if n.is_sign_negative() => { let t = show(-*n); match k { "0" => format!("({t})"), "2" => format!("- {t}"), "3" => format!("{t}-"), "4" => format!("{t} -"), _ => format!("-{t}") } }
                    _ => match o(&["чц", "nd"]).and_then(|x| x.parse::<u32>().ok()).filter(|x| *x > 0 && *x < 28) {
                        // too long for so many digits: nines, as the platform shows it
                        Some(c) if n.abs() >= rust_decimal::Decimal::from(10u128.pow(c - digits.unwrap_or(0).min(c))) => { let d = digits.unwrap_or(0); let t = "9".repeat(c as usize); let k = (c - d.min(c)) as usize; if d == 0 { t } else { format!("{}{}{}", &t[..k], point, &t[k..]) } }
                        _ => show(*n),
                    },
                };
                // `ЧФ`: the place of the number in a text
                match o(&["чф", "nf"]) {
                    None => t,
                    Some(f) => {
                        let (mut out, mut quote) = (String::new(), None);
                        for c in f.chars() { match quote { None if matches!(c, '\'' | '"') => quote = Some(c), None if matches!(c, 'Ч' | 'N') => out.push_str(&t), Some(q) if q == c => quote = None, _ => out.push(c) } }
                        out
                    }
                }
            }
            Value::Date(0) => String::new(),
            Value::Date(d) => match o(&["дф", "df"]) { Some(p) => value::date_text_in(*d, p, l), None => {
                // in British English and the others a day goes first
                let short = if l.code == "en" && lang.is_some_and(|x| x.len() > 2 && !x.to_uppercase().ends_with("US")) { "dd/MM/yyyy" } else { l.date };
                match o(&["длф", "dlf"]) {
                    Some("D" | "Д") => value::date_text_in(*d, short, l),
                    Some("DD" | "ДД") => value::date_text_in(*d, l.long, l),
                    Some("T" | "В") => value::date_text_in(*d, l.time, l),
                    Some("DT" | "ДВ") => value::date_text_in(*d, &format!("{short} {}", l.time), l),
                    Some("DDT" | "ДДВ") => value::date_text_in(*d, &format!("{} {}", l.long, l.time), l),
                    _ if lang.is_some() => value::date_text_in(*d, &format!("{short} {}", l.time), l),
                    _ => v.text(),
                }
            } },
            Value::Bool(b) => match o(if *b { &["би", "bt"] } else { &["бл", "bf"] }) { Some(t) => t.into(), None if lang.is_some() => if *b { l.yes } else { l.no }.into(), None => v.text() },
            v => self.text(v)?,
        }))
    }
}
