//! What the platform calls in a module by itself: events of objects, sets of records, managers and the application, with their parameters. Events of forms are in `form_words.rs`.
use crate::form_words::Event;
use crate::meta::Kind;
use crate::regions;

const fn on(name: &'static str, ru: &'static str, params: &'static str) -> Event { Event { name, ru, at: "", params } }
const CLIENT: &str = "НаКлиенте";

const FILL: Event = on("Filling", "ОбработкаЗаполнения", "ДанныеЗаполнения, ТекстЗаполнения, СтандартнаяОбработка");
const CHECK: Event = on("FillCheckProcessing", "ОбработкаПроверкиЗаполнения", "Отказ, ПроверяемыеРеквизиты");
const COPY: Event = on("OnCopy", "ПриКопировании", "ОбъектКопирования");
const BEFORE: Event = on("BeforeWrite", "ПередЗаписью", "Отказ");
const AFTER: Event = on("OnWrite", "ПриЗаписи", "Отказ");
const DELETE: Event = on("BeforeDelete", "ПередУдалением", "Отказ");
const CODE: Event = on("OnSetNewCode", "ПриУстановкеНовогоКода", "СтандартнаяОбработка, Префикс");
const NUMBER: Event = on("OnSetNewNumber", "ПриУстановкеНовогоНомера", "СтандартнаяОбработка, Префикс");

const OF_CODED: &[Event] = &[FILL, CHECK, BEFORE, AFTER, COPY, DELETE, CODE];
const OF_EXCHANGE: &[Event] = &[
    FILL, CHECK, BEFORE, AFTER, COPY, DELETE, CODE,
    on("OnSendDataToSlave", "ПриОтправкеДанныхПодчиненному", "ЭлементДанных, ОтправкаЭлемента, СозданиеНачальногоОбраза"), on("OnSendDataToMaster", "ПриОтправкеДанныхГлавному", "ЭлементДанных, ОтправкаЭлемента"),
    on("OnReceiveDataFromSlave", "ПриПолученииДанныхОтПодчиненного", "ЭлементДанных, ПолучениеЭлемента, ОтправкаНазад"), on("OnReceiveDataFromMaster", "ПриПолученииДанныхОтГлавного", "ЭлементДанных, ПолучениеЭлемента, ОтправкаНазад"),
];
const OF_DOCUMENT: &[Event] = &[
    on("Posting", "ОбработкаПроведения", "Отказ, РежимПроведения"), on("UndoPosting", "ОбработкаУдаленияПроведения", "Отказ"), FILL, CHECK, on("BeforeWrite", "ПередЗаписью", "Отказ, РежимЗаписи, РежимПроведения"), AFTER, COPY, DELETE, NUMBER,
];
const OF_PROCESS: &[Event] = &[FILL, CHECK, BEFORE, AFTER, COPY, DELETE, NUMBER];
const OF_TASK: &[Event] = &[on("BeforeExecute", "ПередВыполнением", "Отказ"), on("OnExecute", "ПриВыполнении", "Отказ"), FILL, CHECK, BEFORE, AFTER, COPY, DELETE, NUMBER];
const OF_REPORT: &[Event] = &[on("OnComposeResult", "ПриКомпоновкеРезультата", "ДокументРезультат, ДанныеРасшифровки, СтандартнаяОбработка"), CHECK];
const OF_RECORDS: &[Event] = &[on("BeforeWrite", "ПередЗаписью", "Отказ, Замещение"), on("OnWrite", "ПриЗаписи", "Отказ, Замещение"), CHECK];
const OF_VALUE: &[Event] = &[BEFORE, AFTER, CHECK];

const FORM: Event = on("FormGetProcessing", "ОбработкаПолученияФормы", "ВидФормы, Параметры, ВыбраннаяФорма, ДополнительнаяИнформация, СтандартнаяОбработка");
const CHOICE: Event = on("ChoiceDataGetProcessing", "ОбработкаПолученияДанныхВыбора", "ДанныеВыбора, Параметры, СтандартнаяОбработка");
const SAID: Event = on("PresentationGetProcessing", "ОбработкаПолученияПредставления", "Данные, Представление, СтандартнаяОбработка");
const SAID_BY: Event = on("PresentationFieldsGetProcessing", "ОбработкаПолученияПолейПредставления", "Поля, СтандартнаяОбработка");
const OF_APPLICATION: &[Event] = &[
    Event { at: CLIENT, ..on("BeforeStart", "ПередНачаломРаботыСистемы", "Отказ") }, Event { at: CLIENT, ..on("OnStart", "ПриНачалеРаботыСистемы", "") },
    Event { at: CLIENT, ..on("BeforeExit", "ПередЗавершениемРаботыСистемы", "Отказ, ТекстПредупреждения") }, Event { at: CLIENT, ..on("OnExit", "ПриЗавершенииРаботыСистемы", "") },
    Event { at: CLIENT, ..on("ExternEventProcessing", "ОбработкаВнешнегоСобытия", "Источник, Событие, Данные") },
];
const OF_SESSION: &[Event] = &[on("SessionParametersSetting", "УстановкаПараметровСеанса", "ИменаПараметровСеанса")];
const OF_COMMAND: &[Event] = &[Event { at: CLIENT, ..on("CommandProcessing", "ОбработкаКоманды", "ПараметрКоманды, ПараметрыВыполненияКоманды") }];

/// What a module is, by the names of its file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Module { Common, Form, Object(Kind), Manager(Kind), Value, Application, Session, Command, Service }
impl Module {
    /// `file`: `ObjectModule`, without the ending. `kind`: of its object.
    #[must_use]
    pub fn of(file: &str, kind: Option<Kind>) -> Self {
        match (file, kind) {
            ("ObjectModule" | "RecordSetModule", Some(kind)) => Self::Object(kind),
            ("ManagerModule", Some(kind)) => Self::Manager(kind),
            ("ValueManagerModule", _) => Self::Value,
            ("ManagedApplicationModule" | "OrdinaryApplicationModule", _) => Self::Application,
            ("SessionModule", _) => Self::Session,
            ("CommandModule", _) => Self::Command,
            _ => Self::Common,
        }
    }
    /// What may happen to it; a form has its own words.
    #[must_use]
    pub fn events(self) -> &'static [Event] {
        match self {
            Self::Object(Kind::Document) => OF_DOCUMENT,
            Self::Object(Kind::Process) => OF_PROCESS,
            Self::Object(Kind::Task) => OF_TASK,
            Self::Object(Kind::Report) => OF_REPORT,
            Self::Object(Kind::Processor) => &[CHECK],
            Self::Object(Kind::Exchange) => OF_EXCHANGE,
            Self::Object(kind) if kind.coded() => OF_CODED,
            Self::Object(_) => OF_RECORDS,
            Self::Manager(kind) if kind.has_ref() => &[CHOICE, FORM, SAID, SAID_BY],
            Self::Manager(Kind::Constant) => &[],
            Self::Manager(_) => &[FORM],
            Self::Value => OF_VALUE,
            Self::Application => OF_APPLICATION,
            Self::Session => OF_SESSION,
            Self::Command => OF_COMMAND,
            Self::Common | Self::Form | Self::Service => &[],
        }
    }
    /// The region of a method by its name and whether others may call it.
    #[must_use]
    pub fn region(self, method: &str, is_export: bool) -> &'static str {
        let is_event = self.events().iter().any(|event| crate::fast::is(event.ru, &method.to_lowercase()) || event.name.eq_ignore_ascii_case(method));
        if is_event { regions::EVENTS } else if is_export { regions::PUBLIC } else { regions::OWN }
    }
}

/// What an event is, in a few words of the window; empty for one without them.
#[must_use]
pub fn told(event: &str) -> &'static str { TOLD.iter().find(|row| row.0 == event).map_or("", |row| row.1) }
const TOLD: &[(&str, &str)] = words!(&[
    ("Filling", "Новый объект заполняется"), ("FillCheckProcessing", "Проверка заполнения перед записью"), ("OnCopy", "Создан копированием"), ("BeforeWrite", "Перед записью"), ("OnWrite", "При записи, можно отменить"), ("BeforeDelete", "Перед удалением"),
    ("OnSetNewCode", "Присваивается новый код"), ("OnSetNewNumber", "Присваивается новый номер"), ("Posting", "Документ проводится"), ("UndoPosting", "Проведение отменяется"), ("BeforeExecute", "Перед выполнением задачи"), ("OnExecute", "Задача выполнена"),
    ("OnComposeResult", "Отчёт формируется"), ("OnSendDataToSlave", "Данные уходят в подчинённый узел"), ("OnSendDataToMaster", "Данные уходят в главный узел"), ("OnReceiveDataFromSlave", "Данные пришли из подчинённого узла"), ("OnReceiveDataFromMaster", "Данные пришли из главного узла"),
    ("FormGetProcessing", "Выбирается форма для открытия"), ("ChoiceDataGetProcessing", "Ввод по строке: что предложить"), ("PresentationGetProcessing", "Как объект называется на экране"), ("PresentationFieldsGetProcessing", "Какие поля нужны для названия"),
    ("BeforeStart", "Перед началом работы"), ("OnStart", "Программа начала работу"), ("BeforeExit", "Перед завершением работы"), ("OnExit", "Программа завершает работу"), ("ExternEventProcessing", "Сообщение от оборудования"), ("SessionParametersSetting", "Нужны параметры сеанса"), ("CommandProcessing", "Команда нажата"),
    ("OnCreateAtServer", "Форма создаётся на сервере"), ("OnOpen", "Форма открывается"), ("OnReopen", "Открытая форма вызвана ещё раз"), ("BeforeClose", "Перед закрытием, можно отменить"), ("OnClose", "Форма закрывается"), ("OnReadAtServer", "Объект прочитан из базы"), ("BeforeWriteAtServer", "Перед записью на сервере"),
    ("OnWriteAtServer", "При записи, в транзакции"), ("AfterWriteAtServer", "После записи на сервере"), ("AfterWrite", "После записи"), ("NotificationProcessing", "Пришло сообщение от другой формы"), ("ChoiceProcessing", "Значение выбрано в другой форме"), ("FillCheckProcessingAtServer", "Проверка заполнения на сервере"),
    ("URLGetProcessing", "Нужна ссылка на форму"), ("URLProcessing", "Нажата ссылка"), ("ExternalEvent", "Сообщение от оборудования"), ("NavigationProcessing", "Переход внутри формы"), ("BeforeLoadDataFromSettingsAtServer", "Перед загрузкой сохранённых настроек"), ("OnLoadDataFromSettingsAtServer", "Сохранённые настройки загружены"), ("OnSaveDataInSettingsAtServer", "Настройки сохраняются"),
    ("OnChange", "Значение изменено"), ("Click", "Нажатие мышью"), ("OnClick", "Нажатие мышью"), ("StartChoice", "Нажата кнопка выбора"), ("Clearing", "Нажата кнопка очистки"), ("Opening", "Нажата кнопка открытия"), ("Creating", "Нажата кнопка создания"), ("Tuning", "Нажаты стрелки числа"), ("AutoComplete", "Набирается текст: что предложить"), ("TextEditEnd", "Ввод текста закончен"), ("EditTextChange", "Текст меняется при наборе"),
    ("Selection", "Двойной щелчок или Enter"), ("OnActivate", "Поле стало текущим"), ("OnActivateRow", "Другая строка стала текущей"), ("OnActivateCell", "Другая ячейка стала текущей"), ("OnActivateField", "Другая колонка стала текущей"), ("BeforeAddRow", "Перед добавлением строки"), ("BeforeRowChange", "Перед изменением строки"), ("OnStartEdit", "Строку начали менять"), ("BeforeEditEnd", "Перед окончанием изменения строки"), ("OnEditEnd", "Строка изменена"),
    ("BeforeDeleteRow", "Перед удалением строки"), ("AfterDeleteRow", "Строка удалена"), ("ValueChoice", "Значение выбрано в списке"), ("BeforeExpand", "Перед раскрытием ветки"), ("BeforeCollapse", "Перед сворачиванием ветки"), ("DragStart", "Начато перетаскивание"), ("DragCheck", "Можно ли положить сюда"), ("Drag", "Положено перетаскиванием"), ("DragEnd", "Перетаскивание закончено"), ("OnGetDataAtServer", "Строки списка получены"),
    ("OnCurrentPageChange", "Открыта другая страница"), ("DetailProcessing", "Нажата расшифровка"), ("DocumentComplete", "Страница загружена"), ("OnPeriodOutput", "Рисуется день календаря"),
]);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_event_is_told() {
        let modules = Kind::ALL.into_iter().flat_map(|kind| [Module::Object(kind), Module::Manager(kind)]).chain([Module::Value, Module::Application, Module::Session, Module::Command]);
        let own = modules.flat_map(Module::events);
        let of_forms = ["Form", "InputField", "Table", "LabelField", "PictureField", "Pages", "SpreadSheetDocumentField", "HTMLDocumentField", "CalendarField"].into_iter().flat_map(crate::form_words::events);
        let silent: Vec<&str> = own.chain(of_forms).map(|event| event.name).filter(|name| told(name).is_empty()).collect();
        assert_eq!(silent, Vec::<&str>::new(), "these events have no words");
    }
}
