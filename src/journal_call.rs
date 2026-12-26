//! The event journal for modules: `ЗаписьЖурналаРегистрации`, `ВыгрузитьЖурналРегистрации` into a table or a file of XML, values to choose from, what is written at all.
use crate::db::Sql;
use crate::interp::{num, truth, Exc, Interp, Res};
use crate::jobs::{given, need};
use crate::journal::{Entry, Filter, Level, Said, Status};
use crate::objects::{Col, MapObj, Obj, Table};
use crate::value::{self, Value};
use std::cell::RefCell;
use std::io::Write;

/// Names of events of the platform and how people read them, from the public documentation as remembered.
const EVENTS: &[(&str, &str)] = &[
    ("_$Access$_.Access", "Доступ. Доступ"), ("_$Access$_.AccessDenied", "Доступ. Отказ в доступе"),
    ("_$Data$_.New", "Данные. Добавление"), ("_$Data$_.Update", "Данные. Изменение"), ("_$Data$_.Delete", "Данные. Удаление"), ("_$Data$_.Post", "Данные. Проведение"), ("_$Data$_.Unpost", "Данные. Отмена проведения"),
    ("_$Data$_.NewPredefinedData", "Данные. Добавление предопределенных данных"), ("_$Data$_.UpdatePredefinedData", "Данные. Изменение предопределенных данных"), ("_$Data$_.DeletePredefinedData", "Данные. Удаление предопределенных данных"),
    ("_$Data$_.PredefinedDataInitialization", "Данные. Инициализация предопределенных данных"), ("_$Data$_.PredefinedDataInitializationDataNotFound", "Данные. Инициализация предопределенных данных. Данные не найдены"), ("_$Data$_.SetPredefinedDataInitialization", "Данные. Установка инициализации предопределенных данных"),
    ("_$Data$_.SetStandardODataInterfaceContent", "Данные. Изменение состава стандартного интерфейса OData"), ("_$Data$_.TotalsMaxPeriodUpdate", "Данные. Изменение максимального периода рассчитанных итогов"), ("_$Data$_.TotalsMinPeriodUpdate", "Данные. Изменение минимального периода рассчитанных итогов"),
    ("_$Data$_.NewVersion", "Данные. Добавление версии"), ("_$Data$_.DeleteVersions", "Данные. Удаление версий"), ("_$Data$_.VersionCommentUpdate", "Данные. Изменение комментария версии"),
    ("_$InfoBase$_.ConfigUpdate", "Информационная база. Изменение конфигурации"), ("_$InfoBase$_.ConfigExtensionUpdate", "Информационная база. Изменение расширения конфигурации"), ("_$InfoBase$_.DBConfigUpdate", "Информационная база. Изменение конфигурации базы данных"), ("_$InfoBase$_.DBConfigUpdateStart", "Информационная база. Запуск обновления конфигурации базы данных"),
    ("_$InfoBase$_.DBConfigExtensionUpdate", "Информационная база. Изменение расширения конфигурации базы данных"), ("_$InfoBase$_.DBConfigBackgroundUpdateStart", "Информационная база. Запуск фонового обновления"), ("_$InfoBase$_.DBConfigBackgroundUpdateFinish", "Информационная база. Завершение фонового обновления"), ("_$InfoBase$_.DBConfigBackgroundUpdateCancel", "Информационная база. Отмена фонового обновления"),
    ("_$InfoBase$_.DBConfigBackgroundUpdateSuspend", "Информационная база. Приостановка фонового обновления"), ("_$InfoBase$_.DBConfigBackgroundUpdateResume", "Информационная база. Продолжение фонового обновления"),
    ("_$InfoBase$_.DumpStart", "Информационная база. Начало выгрузки в файл"), ("_$InfoBase$_.DumpFinish", "Информационная база. Окончание выгрузки в файл"), ("_$InfoBase$_.DumpError", "Информационная база. Ошибка выгрузки в файл"),
    ("_$InfoBase$_.RestoreStart", "Информационная база. Начало загрузки из файла"), ("_$InfoBase$_.RestoreFinish", "Информационная база. Окончание загрузки из файла"), ("_$InfoBase$_.RestoreError", "Информационная база. Ошибка загрузки из файла"), ("_$InfoBase$_.EraseData", "Информационная база. Удаление данных информационной базы"),
    ("_$InfoBase$_.EventLogReduce", "Информационная база. Сокращение журнала регистрации"), ("_$InfoBase$_.EventLogReduceError", "Информационная база. Ошибка сокращения журнала регистрации"), ("_$InfoBase$_.EventLogSettingsUpdate", "Информационная база. Изменение параметров журнала регистрации"), ("_$InfoBase$_.EventLogSettingsUpdateError", "Информационная база. Ошибка изменения параметров журнала регистрации"),
    ("_$InfoBase$_.InfoBaseAdmParamsUpdate", "Информационная база. Изменение параметров информационной базы"), ("_$InfoBase$_.InfoBaseAdmParamsUpdateError", "Информационная база. Ошибка изменения параметров информационной базы"), ("_$InfoBase$_.MasterNodeUpdate", "Информационная база. Изменение главного узла"), ("_$InfoBase$_.RegionalSettingsUpdate", "Информационная база. Изменение региональных установок"),
    ("_$InfoBase$_.PredefinedDataUpdate", "Информационная база. Обновление предопределенных данных"), ("_$InfoBase$_.SetPredefinedDataUpdate", "Информационная база. Установить обновление предопределенных данных"),
    ("_$InfoBase$_.TARInfo", "Тестирование и исправление. Сообщение"), ("_$InfoBase$_.TARMess", "Тестирование и исправление. Предупреждение"), ("_$InfoBase$_.TARImportant", "Тестирование и исправление. Ошибка"),
    ("_$Job$_.Start", "Фоновое задание. Запуск"), ("_$Job$_.Succeed", "Фоновое задание. Успешное завершение"), ("_$Job$_.Fail", "Фоновое задание. Ошибка выполнения"), ("_$Job$_.Cancel", "Фоновое задание. Отмена"), ("_$Job$_.Terminate", "Фоновое задание. Принудительное завершение"),
    ("_$OpenIDProvider$_.PositiveAssertion", "Провайдер OpenID. Подтверждено"), ("_$OpenIDProvider$_.NegativeAssertion", "Провайдер OpenID. Отклонено"), ("_$PerformError$_", "Ошибка выполнения"),
    ("_$Session$_.Start", "Сеанс. Начало"), ("_$Session$_.Finish", "Сеанс. Завершение"), ("_$Session$_.Authentication", "Сеанс. Аутентификация"), ("_$Session$_.AuthenticationError", "Сеанс. Ошибка аутентификации"), ("_$Session$_.AuthenticationFirstFactor", "Сеанс. Аутентификация первый фактор"), ("_$Session$_.ConfigExtensionApplyError", "Сеанс. Ошибка применения расширения конфигурации"),
    ("_$Transaction$_.Begin", "Транзакция. Начало"), ("_$Transaction$_.Commit", "Транзакция. Фиксация"), ("_$Transaction$_.Rollback", "Транзакция. Отмена"),
    ("_$User$_.New", "Пользователи. Добавление"), ("_$User$_.Update", "Пользователи. Изменение"), ("_$User$_.Delete", "Пользователи. Удаление"), ("_$User$_.NewError", "Пользователи. Ошибка добавления"), ("_$User$_.UpdateError", "Пользователи. Ошибка изменения"), ("_$User$_.DeleteError", "Пользователи. Ошибка удаления"),
    ("_$User$_.AuthenticationLock", "Пользователи. Блокировка аутентификации"), ("_$User$_.AuthenticationUnlock", "Пользователи. Разблокировка аутентификации"), ("_$User$_.AuthenticationUnlockError", "Пользователи. Ошибка разблокировки аутентификации"),
];
const APPS: [(&str, &str); 7] = [("1CV8C", "Тонкий клиент"), ("1CV8", "Толстый клиент"), ("WebClient", "Веб-клиент"), ("Designer", "Конфигуратор"), ("COMConnection", "Внешнее соединение"), ("WSConnection", "Сессия веб-сервиса"), ("BackgroundJob", "Фоновое задание")];
/// Columns of the table and their English names, those of the XML too.
pub(crate) const COLS: [(&str, &str); 21] = [
    ("Уровень", "Level"), ("Дата", "Date"), ("ИмяПриложения", "ApplicationName"), ("ПредставлениеПриложения", "ApplicationPresentation"), ("Событие", "Event"), ("ПредставлениеСобытия", "EventPresentation"), ("Пользователь", "User"), ("ИмяПользователя", "UserName"), ("Компьютер", "Computer"),
    ("Метаданные", "Metadata"), ("ПредставлениеМетаданных", "MetadataPresentation"), ("Комментарий", "Comment"), ("Данные", "Data"), ("ПредставлениеДанных", "DataPresentation"), ("СтатусТранзакции", "TransactionStatus"), ("Транзакция", "TransactionID"),
    ("Соединение", "Connection"), ("Сеанс", "Session"), ("РабочийСервер", "ServerName"), ("ОсновнойIPПорт", "PrimaryIPPort"), ("ВспомогательныйIPПорт", "SyncPort"),
];
const LEVELS: &str = "УровеньЖурналаРегистрации";
const STATUSES: &str = "СтатусТранзакцииЗаписиЖурналаРегистрации";
const USE: &str = "ИспользованиеСобытияЖурналаРегистрации";
const FIELDS: &str = "ОписаниеИспользованияСобытияДоступЖурналаРегистрации";
/// How many events are read at once.
const PAGE: usize = 5000;

/// `Данные. Изменение` for `_$Data$_.Update`; an event of a module is shown as it is.
pub(crate) fn event_title(name: &str) -> &str { EVENTS.iter().find(|e| e.0 == name).map_or(name, |e| e.1) }
fn app_title(name: &str) -> &str { APPS.iter().find(|a| a.0 == name).map_or(name, |a| a.1) }
fn level(v: &Value) -> Res<Level> { match v { Value::Sys(k, n) if &**k == LEVELS => Level::ALL.into_iter().find(|l| l.name() == &**n).ok_or_else(|| "Неверный уровень журнала регистрации".into()), _ => Err("Нужно значение УровеньЖурналаРегистрации".into()) } }
/// A value or a collection of them: an array, a list of values.
fn many(v: &Value) -> Vec<Value> {
    let Value::Obj(o) = v else { return vec![v.clone()] };
    match match &**o { Obj::Fixed(x) => &**x, x => x } {
        Obj::Array(a) => a.borrow().clone(),
        Obj::Choice(t) => t.rows.borrow().iter().filter_map(|r| if let Obj::Row(_, c) = &**r { c.borrow().first().cloned() } else { None }).collect(),
        _ => vec![v.clone()],
    }
}
fn array(v: Vec<Value>) -> Value { Value::obj(Obj::Array(RefCell::new(v))) }

impl Interp {
    /// How an event is shown, for a window.
    pub fn event_title(name: &str) -> &str { event_title(name) }
    pub fn event_app(name: &str) -> &str { app_title(name) }
    /// `Справочник. Товары`: the word of the kind and the title of the object.
    pub fn event_meta(&self, path: &str) -> String {
        if path.is_empty() { return String::new() }
        let title = self.meta_call(path, "представление", &[]).ok().flatten().and_then(|v| self.text(&v).ok()).filter(|t| !t.is_empty());
        match path.split_once('.') { Some((k, n)) => format!("{k}. {}", title.unwrap_or_else(|| n.into())), None => path.into() }
    }
    /// `Заказ клиента`: how one object of this kind is called, empty when the configuration does not say.
    pub fn event_thing(&self, path: &str) -> String { if path.is_empty() { return String::new() } self.meta_get(path, "представлениеобъекта").ok().flatten().and_then(|v| self.text(&v).ok()).unwrap_or_default() }
    fn event_filter(&self, v: Option<&Value>) -> Res<Filter> {
        let mut f = Filter::default();
        let Some(v) = v.filter(|v| !matches!(v, Value::Undefined)) else { return Ok(f) };
        let bad = || Exc::from("Отбор журнала регистрации: нужна структура");
        let Value::Obj(o) = v else { return Err(bad()) };
        let Obj::Struct(s) = (match &**o { Obj::Fixed(x) => &**x, x => x }) else { return Err(bad()) };
        for n in s.borrow().iter().filter(|n| !matches!(n.value, Value::Undefined)) {
            let low = COLS.iter().find(|c| c.1.to_lowercase() == *n.low).map_or(n.low.to_string(), |c| c.0.to_lowercase());
            let all = many(&n.value);
            let texts = || all.iter().map(|v| self.text(v)).collect::<Res<Vec<_>>>();
            let date = || match &n.value { Value::Date(0) => Ok(None), Value::Date(d) => Ok(Some(*d)), _ => Err(Exc::from(format!("Отбор журнала регистрации: «{}» должно быть датой", n.name))) };
            match &*low {
                "датаначала" | "startdate" => f.from = date()?,
                "датаокончания" | "enddate" => f.to = date()?,
                "уровень" => f.levels = all.iter().map(level).collect::<Res<_>>()?,
                "событие" => f.events = texts()?, "компьютер" => f.computers = texts()?, "имяприложения" => f.apps = texts()?,
                "сеанс" => f.sessions = all.iter().map(|v| num(v).map(|n| n.trunc().try_into().unwrap_or(-1))).collect::<Res<_>>()?,
                "метаданные" => f.metadata = all.iter().map(|v| match v { Value::Sys(k, p) if &**k == crate::metadata::META => Ok(p.to_string()), v => self.text(v) }).collect::<Res<_>>()?,
                "пользователь" | "имяпользователя" => for v in &all {
                    match v {
                        Value::Obj(o) if matches!(&**o, Obj::User(_)) => if let Obj::User(u) = &**o { f.users.push(u.rec.borrow().id) },
                        v => { let t = self.text(v)?; match crate::meta::uuid(&t) { Some(id) => f.users.push(id), None => f.names.push(t) } }
                    }
                },
                "данные" => f.data = Some(self.event_bytes(&n.value)), "представлениеданных" => f.data_text = self.text(&n.value)?, "комментарий" => f.comment = self.text(&n.value)?, "транзакция" => f.transaction = self.text(&n.value)?,
                "статустранзакции" => f.statuses = all.iter().map(|v| match v { Value::Sys(k, x) if &**k == STATUSES => Status::ALL.into_iter().find(|s| s.name() == &**x).ok_or_else(|| Exc::from("Неверный статус транзакции")), _ => Err("Нужно значение СтатусТранзакцииЗаписиЖурналаРегистрации".into()) }).collect::<Res<_>>()?,
                // there are no servers and no separated data here
                "соединение" | "рабочийсервер" | "основнойipпорт" | "вспомогательныйipпорт" | "разделениеданныхсеанса" | "sessiondataseparation" => {}
                _ => return Err(format!("Отбор журнала регистрации: неизвестное свойство «{}»", n.name).into()),
            }
        }
        Ok(f)
    }
    pub(crate) fn event_cell(&self, e: &Entry, k: usize) -> Value {
        match k {
            0 => Value::Sys(LEVELS.into(), e.level.name().into()), 1 => Value::Date(e.date), 2 => Value::str(&e.app), 3 => Value::str(app_title(&e.app)), 4 => Value::str(&e.event), 5 => Value::str(event_title(&e.event)),
            6 => value::uuid(&e.user), 7 => Value::str(&e.user_name), 8 => Value::str(&e.computer), 9 => Value::str(&e.metadata), 10 => Value::str(&self.event_meta(&e.metadata)), 11 => Value::str(&e.comment),
            12 => self.event_data(e), 13 => Value::str(&e.data_text), 14 => Value::Sys(STATUSES.into(), e.status.name().into()), 15 => Value::str(&e.transaction), 16 | 17 => Value::int(e.session), 18 => Value::str(""), _ => Value::int(0),
        }
    }
    /// Events of a filter by pages, the newest first.
    fn event_pages(&self, f: &Filter, most: usize, mut each: impl FnMut(Vec<Entry>) -> Res<()>) -> Res<()> {
        let (mut at, mut left) = (None, most);
        while left > 0 {
            let n = left.min(PAGE);
            let page = self.events(f, at, n)?;
            let got = page.len();
            at = page.last().map(Entry::place);
            left -= got;
            if got > 0 { each(page)? }
            if got < n { break }
        }
        Ok(())
    }
    fn event_table(&self, t: &Table, f: &Filter, cols: &str, most: usize) -> Res<()> {
        let want: Vec<(usize, &str)> = if cols.trim().is_empty() { COLS.iter().enumerate().map(|c| (c.0, c.1.0)).collect() } else {
            cols.split(',').map(str::trim).filter(|c| !c.is_empty()).map(|c| { let low = c.to_lowercase(); COLS.iter().enumerate().find_map(|(k, x)| if x.0.to_lowercase() == low { Some((k, x.0)) } else if x.1.to_lowercase() == low { Some((k, x.1)) } else { None }).ok_or_else(|| Exc::from(format!("В журнале регистрации нет колонки «{c}»"))) }).collect::<Res<_>>()?
        };
        let any = || crate::meta::Ty { any: true, ..Default::default() };
        *t.cols.borrow_mut() = want.iter().map(|c| Col { name: c.1.into(), low: c.1.to_lowercase().into(), ty: any() }).collect();
        let mut rows = vec![];
        self.event_pages(f, most, |page| { rows.extend(page.iter().map(|e| want.iter().map(|c| self.event_cell(e, c.0)).collect::<Vec<_>>())); Ok(()) })?;
        t.rows.borrow_mut().clear();
        // as they happened
        for r in rows.into_iter().rev() { t.push(r); }
        Ok(())
    }
    /// The names of the elements are those of the journal of 1C; the data are only their text. The oldest first: places of pages are read before.
    fn event_xml(&self, path: &str, f: &Filter, most: usize) -> Res<()> {
        let bad = |x: std::io::Error| Exc::from(format!("{path}: {x}"));
        let mut all = vec![];
        self.event_pages(f, most, |p| { all.extend(p); Ok(()) })?;
        crate::allow::write(path)?;
        let mut o = std::io::BufWriter::new(std::fs::File::create(path).map_err(bad)?);
        o.write_all(crate::journal_out::HEAD.as_bytes()).map_err(bad)?;
        for e in all.iter().rev() { o.write_all(self.event_element(e)?.as_bytes()).map_err(bad)? }
        o.write_all(crate::journal_out::TAIL.as_bytes()).and_then(|_| o.flush()).map_err(bad)
    }
    /// `ПолучитьЗначенияОтбораЖурналаРегистрации`: for each column a map of values with their texts.
    fn event_choice(&self, cols: &str, f: &Filter) -> Res {
        let out = RefCell::new(vec![]);
        for c in cols.split(',').map(str::trim).filter(|c| !c.is_empty()) {
            let low = c.to_lowercase();
            let name = COLS.iter().find(|x| x.1.to_lowercase() == low).map_or(low.clone(), |x| x.0.to_lowercase());
            let sql = match &*name {
                "событие" => "\"Событие\"", "компьютер" => "\"Компьютер\"", "имяприложения" => "\"Приложение\"", "метаданные" => "\"Метаданные\"", "сеанс" => "\"Сеанс\"", "уровень" => "\"Уровень\"", "пользователь" | "имяпользователя" => "\"ИмяПользователя\", \"Пользователь\"",
                "рабочийсервер" | "основнойipпорт" | "вспомогательныйipпорт" => "", "разделениеданныхсеанса" => "",
                // there is no separated data: maps with nothing in them
                n if n.starts_with("разделениеданныхсеанса.") => {
                    let inner = RefCell::new(vec![]);
                    crate::interp::struct_put(&inner, c.split_once('.').map_or("", |x| x.1), Value::obj(Obj::Map(Default::default())))?;
                    crate::interp::struct_put(&out, "РазделениеДанныхСеансаЗначения", Value::obj(Obj::Struct(inner)))?;
                    continue
                }
                _ => return Err(format!("Нет значений отбора журнала регистрации для колонки «{c}»").into()),
            };
            let mut m = MapObj::default();
            for r in if sql.is_empty() { vec![] } else { self.event_values(sql, f)? } {
                let (k, v) = match (&*name, &r[0], r.get(1)) {
                    ("пользователь" | "имяпользователя", Sql::Text(n), Some(Sql::Blob(id))) => (value::uuid(&id[..].try_into().unwrap_or_default()), n.clone()),
                    ("уровень", Sql::Int(n), _) => { let l = Level::ALL[(*n).clamp(0, 3) as usize]; (Value::Sys(LEVELS.into(), l.name().into()), l.name().into()) }
                    (_, Sql::Int(n), _) => (Value::int(*n), n.to_string()),
                    ("событие", Sql::Text(t), _) => (Value::str(t), event_title(t).into()), ("имяприложения", Sql::Text(t), _) => (Value::str(t), app_title(t).into()), ("метаданные", Sql::Text(t), _) => if t.is_empty() { continue } else { (Value::str(t), self.event_meta(t)) },
                    (_, Sql::Text(t), _) => (Value::str(t), t.clone()), _ => continue,
                };
                crate::interp::map_put(&mut m, k, Value::str(&v));
            }
            crate::interp::struct_put(&out, c, Value::obj(Obj::Map(RefCell::new(m))))?;
        }
        Ok(Value::obj(Obj::Struct(out)))
    }
    /// `Новый ОписаниеИспользованияСобытияДоступЖурналаРегистрации(Объект)`
    pub(crate) fn event_use_new(&self, a: &[Value]) -> Res { crate::builtins::props(FIELDS, vec![("Объект", given(a, 0).cloned().unwrap_or(Value::str(""))), ("ПоляДоступа", array(vec![])), ("ПоляРегистрации", array(vec![]))]) }
    pub(crate) fn journal_call(&self, low: &str, a: &[Value]) -> Option<Res> {
        let arg = |i: usize| given(a, i).filter(|v| !matches!(v, Value::Undefined));
        let text = |i: usize| arg(i).map_or(Ok(String::new()), |v| self.text(v));
        (|| Ok(Some(match low {
            "записьжурналарегистрации" | "writelogevent" => {
                let event = self.text(need(a, 0)?)?;
                let level = arg(1).map_or(Ok(Level::Information), level)?;
                let meta = match arg(2) { None => String::new(), Some(Value::Sys(k, p)) if &**k == crate::metadata::META => p.to_string(), Some(v) => self.text(v)? };
                let with = match arg(5) { None => false, Some(Value::Sys(k, n)) if &**k == "РежимТранзакцииЗаписиЖурналаРегистрации" => &**n == "Транзакционная", _ => return Err("Нужно значение РежимТранзакцииЗаписиЖурналаРегистрации".into()) };
                // the transaction may be broken already: then a reference has no text, and it is still written
                let title = arg(3).map(|v| match v { Value::Obj(o) if matches!(&**o, Obj::Struct(_) | Obj::Map(_) | Obj::Array(_)) => String::new(), v => self.text(v).unwrap_or_default() }).unwrap_or_default();
                self.journal_say(level, Said { event: event.into(), meta, data: arg(3).map(|v| self.event_bytes(v)).unwrap_or_default(), text: title, comment: text(4)? }, with);
                Value::Undefined
            }
            "представлениеприложения" | "applicationpresentation" => Value::str(app_title(&self.text(need(a, 0)?)?)),
            "представлениесобытияжурналарегистрации" | "eventlogeventpresentation" => Value::str(event_title(&self.text(need(a, 0)?)?)),
            "выгрузитьжурналрегистрации" | "unloadeventlog" => {
                if arg(3).is_some() { return Err("ВыгрузитьЖурналРегистрации: чтение из файла журнала не поддерживается".into()) }
                let f = self.event_filter(arg(1))?;
                let most = match arg(4) { None => usize::MAX, Some(v) => match crate::interp::idx(v)? { 0 => usize::MAX, n => n } };
                match need(a, 0)? {
                    Value::Obj(o) if matches!(&**o, Obj::Table(_)) => if let Obj::Table(t) = &**o { self.event_table(t, &f, &text(2)?, most)? },
                    Value::Str(p) => self.event_xml(p, &f, most)?,
                    _ => return Err("ВыгрузитьЖурналРегистрации: нужна таблица значений или имя файла".into()),
                }
                Value::Undefined
            }
            "получитьзначенияотборажурналарегистрации" | "geteventlogfiltervalues" => self.event_choice(&self.text(need(a, 0)?)?, &self.event_filter(arg(1))?)?,
            "очиститьжурналрегистрации" | "cleareventlog" => {
                let f = self.event_filter(arg(0))?;
                // nobody takes single events out of it
                if f != (Filter { to: f.to, ..Default::default() }) { return Err("ОчиститьЖурналРегистрации: в отборе может быть только ДатаОкончания".into()) }
                self.clear_events(f.to)?;
                Value::Undefined
            }
            "установитьиспользованиежурналарегистрации" | "seteventlogusing" => {
                let on: Vec<Level> = many(need(a, 0)?).iter().map(level).collect::<Res<_>>()?;
                for l in Level::ALL { self.event_rule(&(l as u8).to_string(), on.contains(&l), vec![])? }
                Value::Undefined
            }
            "получитьиспользованиежурналарегистрации" | "geteventlogusing" => { let r = self.event_rules()?; array(Level::ALL.into_iter().filter(|l| r.level(*l)).map(|l| Value::Sys(LEVELS.into(), l.name().into())).collect()) }
            "установитьиспользованиесобытияжурналарегистрации" | "seteventlogeventuse" => {
                let event = self.text(need(a, 0)?)?;
                if !EVENTS.iter().any(|e| e.0 == event) { return Err(format!("Неизвестное событие журнала регистрации «{event}»").into()) }
                let v = need(a, 1)?;
                let (on, more) = match v {
                    Value::Bool(b) => (*b, vec![]),
                    v => {
                        let mut out = vec![];
                        for d in many(&self.get(v, "описаниеиспользования")?).iter().filter(|d| !matches!(d, Value::Undefined)) {
                            let s = RefCell::new(vec![]);
                            for n in ["Объект", "ПоляДоступа", "ПоляРегистрации"] { crate::interp::struct_put(&s, n, self.get(d, &n.to_lowercase())?)? }
                            out.push(Value::obj(Obj::Struct(s)));
                        }
                        (truth(&self.get(v, "использование")?)?, if out.is_empty() { vec![] } else { self.store_new(&array(out), false)? })
                    }
                };
                self.event_rule(&event, on, more)?;
                Value::Undefined
            }
            "получитьиспользованиесобытияжурналарегистрации" | "geteventlogeventuse" => {
                let event = self.text(need(a, 0)?)?;
                let (on, more) = self.event_rules()?.event(&event);
                let all = match self.store_value(&more)? { Value::Undefined => vec![], v => many(&v).iter().map(|d| crate::builtins::props(FIELDS, vec![("Объект", self.get(d, "объект")?), ("ПоляДоступа", self.get(d, "полядоступа")?), ("ПоляРегистрации", self.get(d, "полярегистрации")?)])).collect::<Res<_>>()? };
                crate::builtins::props(USE, vec![("Использование", Value::Bool(on)), ("ОписаниеИспользования", array(all))])?
            }
            _ => return Ok(None),
        })))().transpose()
    }
}
