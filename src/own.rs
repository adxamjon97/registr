//! Global managers with little or nothing behind them here. What a configuration asks before it uses a service is answered truly: there are no talks, no full-text index; then it goes on without them.
//! `КритерииОтбора` works: `Найти` gives the objects that hold the value.
use crate::text::Text;
use crate::interp::{Interp, Res};
use crate::jobs::{given, need};
use crate::meta::{child, Kind};
use crate::objects::Obj;
use crate::value::Value;
use std::cell::RefCell;
use std::rc::Rc;

/// A thing that is equal only to itself.
#[derive(Clone)]
pub struct Same(pub Rc<Obj>);
impl PartialEq for Same { fn eq(&self, o: &Same) -> bool { Rc::ptr_eq(&self.0, &o.0) } }
impl std::fmt::Debug for Same { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("…") } }
#[derive(Clone, Debug, PartialEq)]
pub enum Own { /** `ИсторияРаботыПользователя` */ Seen, /** `БлокировкаАутентификации`: how many wrong passwords in a row, and for how long the name is shut then. */ Shut, /** `КлиентскоеПриложение` */ App, /** `РегистрСведенийКлючЗаписи.X`: its values by the names of the fields. */ RecordKey(usize, Same), /** `ПрофилиБезопасности`: ours, see `allow.rs`. */ Profiles, Criteria, Criterion(Text), Extensions, /** `ВнешниеОтчеты`, `ВнешниеОбработки` */ Outer(bool), Talks, Search, Vaults, /** `ДополнительныеНастройкиАутентификации` and its list, see `leaks.rs`. */ Authentication, Leaks, Policies, XmlText, Passwords, /** `ХранилищаНастроек` and one of them. */ WsRefs, Services, Sources, Storages, Storage(Text), Indexes(Rc<RefCell<Vec<String>>>), /** `ПодчиненныеЭлементы` of an element of a form. */ Kids(Same, usize), /** `Диаграмма` and its parts, see `board.rs`. */ Plot(crate::board::Plot), /** `ГрафическаяСхема`, see `route_value.rs`. */ Scheme(crate::route_value::Scheme) }
const NAMES: [(&str, &str, Own, &str); 18] = [
    ("дополнительныенастройкиаутентификации", "additionalauthenticationsettings", Own::Authentication, "МенеджерДополнительныхНастроекАутентификации"),
    ("профилибезопасности", "securityprofiles", Own::Profiles, "МенеджерПрофилейБезопасности"),
    ("блокировкааутентификации", "authenticationlock", Own::Shut, "МенеджерБлокировкиАутентификации"),
    ("клиентскоеприложение", "clientapplication", Own::App, "МенеджерКлиентскогоПриложения"),
    ("внешниеотчеты", "externalreports", Own::Outer(true), "ВнешниеОтчетыМенеджер"), ("внешниеобработки", "externaldataprocessors", Own::Outer(false), "ВнешниеОбработкиМенеджер"),
    ("критерииотбора", "filtercriteria", Own::Criteria, "КритерииОтбораМенеджер"), ("расширенияконфигурации", "configurationextensions", Own::Extensions, "МенеджерРасширенийКонфигурации"), ("системавзаимодействия", "collaborationsystem", Own::Talks, "МенеджерСистемыВзаимодействия"),
    ("полнотекстовыйпоиск", "fulltextsearch", Own::Search, "ПолнотекстовыйПоискМенеджер"), ("внешниехранилищадвоичныхданных", "externalbinarydatastorages", Own::Vaults, "МенеджерВнешнихХранилищДвоичныхДанных"), ("политикипаролейпользователей", "userpasswordpolicies", Own::Policies, "МенеджерПолитикПаролейПользователей"),
    ("wsссылки", "wsreferences", Own::WsRefs, "WSСсылкиМенеджер"), ("внешниеисточникиданных", "externaldatasources", Own::Sources, "ВнешниеИсточникиДанныхМенеджер"), ("сервисыинтеграции", "integrationservices", Own::Services, "МенеджерСервисовИнтеграции"),
    ("обработкастрокиxml", "xmlstringprocessing", Own::XmlText, "ОбработкаСтрокиXML"), ("историяработыпользователя", "userworkhistory", Own::Seen, "МенеджерИсторииРаботыПользователя"), ("хранилищанастроек", "settingsstorages", Own::Storages, "ХранилищаНастроекМенеджер"),
];
pub(crate) fn root(low: &str) -> Option<Value> { NAMES.iter().find(|n| n.0 == low || n.1 == low).map(|n| Value::obj(Obj::Own(n.2.clone()))) }
impl Own {
    pub fn type_name(&self) -> &'static str { match self { Own::Plot(p) => p.type_name(), Own::Scheme(s) => s.type_name(), Own::RecordKey(..) => "КлючЗаписи", Own::Indexes(_) => "ИндексыКоллекции", Own::Kids(..) => "ПодчиненныеЭлементыФормы", Own::Passwords => "ГенераторСлучайныхПаролей", Own::Leaks => "СписокПроверкиРаскрытияПароля", Own::Storage(_) => "ХранилищеНастроекМенеджер", _ => NAMES.iter().find(|n| n.2 == *self).map_or("КритерийОтбораМенеджер", |n| n.3) } }
}
/// The values of a record key as a structure, for a form.
pub(crate) fn key_of(v: Value) -> Value { match &v { Value::Obj(o) => if let Obj::Own(Own::RecordKey(_, k)) = &**o { Value::Obj(k.0.clone()) } else { v }, _ => v } }
fn list(v: Vec<Value>) -> Value { Value::obj(Obj::Array(RefCell::new(v))) }
fn none() -> Value { list(vec![]) }

fn inside(o: &Own, n: &str) -> Value { Value::obj(Obj::Own(if *o == Own::Criteria { Own::Criterion(n.into()) } else { Own::Storage(n.into()) })) }

impl Interp {
    /// `КритерииОтбора.ДокументыКонтрагента`
    /// `СоздатьКлючЗаписи`: the period, the recorder with the line, the dimensions.
    pub(crate) fn record_key(&self, m: usize, from: &Value) -> Res {
        use crate::meta::Role;
        let s = RefCell::new(vec![]);
        for f in self.meta(m).fields.iter().filter(|f| !matches!(f.role, Role::Res | Role::Attr) && f.low != "активность") {
            let v = self.get(from, &f.low).unwrap_or_else(|_| crate::db::default(&f.ty));
            crate::interp::struct_put(&s, &f.name, crate::db::fit(&f.ty, &v))?;
        }
        Ok(Value::obj(Obj::Own(Own::RecordKey(m, Same(Rc::new(Obj::Struct(s)))))))
    }
    /// Elements right under one of a form.
    fn kids_of(&self, f: &Same, k: usize) -> Vec<Value> { crate::form::form(&f.0).items.borrow()[k].kids.iter().map(|k| Interp::item_value(&f.0, *k)).collect() }
    /// The place of an element among them; elements of a form have no equality of their own.
    fn kid_at(&self, f: &Same, k: usize, v: &Value) -> Option<usize> { let Value::Obj(v) = v else { return None }; let Obj::Item(x, n) = &**v else { return None }; if !Rc::ptr_eq(x, &f.0) { return None } crate::form::form(&f.0).items.borrow()[k].kids.iter().position(|i| i == n) }
    pub(crate) fn own_get(&self, o: &Own, low: &str) -> Option<Value> {
        if let Own::Plot(p) = o { return self.board_get(p, low) }
        if let Own::Scheme(s) = o { return self.scheme_get(s, low) }
        if *o == Own::Services { return self.integration(low) }
        if *o == Own::Authentication { return Interp::authentication_get(low) }
        if let Own::Kids(f, k) = o { return self.items_get(&f.0, low).filter(|v| self.kid_at(f, *k, v).is_some()) }
        if let Own::RecordKey(_, k) = o { return self.get(&Value::Obj(k.0.clone()), &crate::meta::std_ru(low).map_or_else(|| low.to_string(), str::to_lowercase)).ok() }
         self.own_names(o).into_iter().find(|n| n.to_lowercase() == low).map(|n| inside(o, &n)) }
    pub(crate) fn own_nth(&self, o: &Own, i: usize) -> Option<Value> { if let Own::Plot(p) = o { return self.board_nth(p, i) } if let Own::Scheme(s) = o { return self.scheme_nth(s, i) } if *o == Own::Services { return self.integrations().into_iter().nth(i) } if let Own::Kids(f, k) = o { return self.kids_of(f, *k).into_iter().nth(i) } if let Own::Indexes(x) = o { return x.borrow().get(i).map(|n| Value::str(n)) } self.own_names(o).into_iter().nth(i).map(|n| inside(o, &n)) }
    fn own_names(&self, o: &Own) -> Vec<String> {
        let dir = match o { Own::Criteria => "FilterCriteria", Own::Storages => "SettingsStorages", _ => return vec![] };
        let mut v: Vec<String> = std::fs::read_dir(self.cfg.root.join(dir)).into_iter().flatten().flatten().filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".xml").map(String::from)).collect();
        v.sort();
        v
    }
    /// The module of the manager of a storage of the configuration: it keeps settings its own way.
    fn storage_module(&self, name: &str) -> Res<Rc<crate::parser::Module>> {
        if let Some(m) = self.modes.storages.borrow().get(name) { return Ok(m.clone()) }
        let full = format!("ХранилищеНастроек.{name}.ManagerModule");
        let m = Rc::new(crate::outline::module(&full, &self.cfg.root.join(format!("SettingsStorages/{name}/Ext/ManagerModule.bsl")), &Default::default()).map_err(|x| format!("{full}: {x}"))?);
        self.modes.storages.borrow_mut().insert(name.into(), m.clone());
        Ok(m)
    }
    /// `Загрузить`, `Сохранить`, `ПолучитьОписание`, `УстановитьОписание` are events of the module; the rest are its own exported methods.
    fn own_storage(&self, name: &str, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let m = self.storage_module(name)?;
        let v = |i: usize| given(a, i).cloned().unwrap_or(Value::Undefined);
        let user = |i: usize| given(a, i).cloned().unwrap_or_else(|| Value::str(&self.access.user.borrow().as_ref().map(|u| u.name.clone()).unwrap_or_default()));
        let (event, mut p, back) = match low {
            "загрузить" | "load" => ("обработказагрузки", vec![v(0), v(1), Value::Undefined, v(2), user(3)], Some(2)),
            "сохранить" | "save" => ("обработкасохранения", vec![v(0), v(1), v(2), v(3), user(4)], None),
            "получитьописание" | "getdescription" => ("обработкаполученияописания", vec![v(0), v(1), Value::obj(crate::settings::description()), user(2)], Some(2)),
            "установитьописание" | "setdescription" => ("обработкаустановкиописания", vec![v(0), v(1), v(2), user(3)], None),
            _ => { if !m.method(low).is_some_and(|f| f.export) { return Ok(None) } return self.call_module(m, low, &mut a.to_vec(), None).map(Some) }
        };
        if m.method(event).is_none() { return Err(format!("Хранилище настроек «{name}»: в модуле менеджера нет процедуры {event}").into()) }
        self.call_module(m, event, &mut p, None)?;
        Ok(Some(back.map_or(Value::Undefined, |i: usize| p[i].clone())))
    }
    pub(crate) fn own_call(&self, o: &Own, low: &str, a: &[Value]) -> Res<Option<Value>> {
        if let Own::Plot(p) = o { return self.board_call(p, low, a) }
        if let Own::Scheme(s) = o { return self.scheme_call(s, low, a) }
        if *o == Own::Services { return self.integrations_call(low) }
        let off = |t: &str| Value::Sys(t.into(), "Запретить".into());
        Ok(Some(match (o, low) {
            // a link or a reference, the date
            (Own::Seen, "добавить" | "add") => {
                let link = match need(a, 0)? { v @ Value::Ref(..) => self.link_of(v, "")?, v => self.text(v)? };
                self.seen.borrow_mut().insert(0, (link.clone(), match given(a, 1) { Some(Value::Date(d)) => *d, _ => crate::value::now() }));
                self.asks.borrow_mut().push(crate::form::Ask::Seen(link));
                Value::Undefined
            }
            (Own::Seen, "получить" | "get") => list(self.seen.borrow().iter().map(|x| crate::builtins::props("ЭлементИсторииРаботыПользователя", vec![("НавигационнаяСсылка", Value::str(&x.0)), ("Дата", Value::Date(x.1))])).collect::<Res<_>>()?),
            (Own::Seen, "удалить" | "delete") => { let t = match given(a, 0) { Some(v @ Value::Obj(_)) => self.text(&self.get(v, "навигационнаяссылка")?)?, Some(v) => self.text(v)?, None => return Err("Недостаточно фактических параметров".into()) }; self.seen.borrow_mut().retain(|x| x.0 != t); Value::Undefined }
            (Own::Criterion(n), "найти" | "find") => list(self.holders(n, need(a, 0)?)?),
            (Own::XmlText, "найтинедопустимыесимволыxml" | "finddisallowedxmlcharacters") => return self.word_call("найтинедопустимыесимволыxml", a).transpose(),
            (Own::Passwords, "случайныйпароль" | "randompassword") => Value::str(&crate::plain::password(given(a, 0).map_or(Ok(8), crate::interp::secs)?.max(0) as usize)),
            (Own::Kids(f, k), "количество" | "count") => Value::int(self.kids_of(f, *k).len() as i64),
            (Own::Kids(..), "найти" | "find") => { let n = self.text(need(a, 0)?)?.to_lowercase(); self.own_get(o, &n).unwrap_or(Value::Undefined) }
            (Own::Kids(f, k), "индекс" | "indexof") => { let v = need(a, 0)?; Value::int(self.kid_at(f, *k, v).map_or(-1, |n| n as i64)) }
            (Own::Kids(f, k), "содержит" | "contains") => { let v = need(a, 0)?; Value::Bool(self.kid_at(f, *k, v).is_some()) }
            (Own::Kids(f, k), "получить" | "get") => { let n = crate::interp::idx(need(a, 0)?)?; self.kids_of(f, *k).into_iter().nth(n).ok_or("Индекс находится за границами коллекции")? }
            (Own::Storage(n), low) => return self.own_storage(n, low, a),
            (Own::Indexes(x), low) => match low {
                "добавить" | "add" => { x.borrow_mut().push(self.text(need(a, 0)?)?); Value::Undefined } "количество" | "count" => Value::int(x.borrow().len() as i64),
                "очистить" | "clear" => { x.borrow_mut().clear(); Value::Undefined }
                "удалить" | "delete" => { let v = need(a, 0)?; match v { Value::Num(_) => { let k = crate::interp::idx(v)?; if k < x.borrow().len() { x.borrow_mut().remove(k); } } v => { let t = self.text(v)?.to_lowercase(); x.borrow_mut().retain(|n| n.to_lowercase() != t) } } Value::Undefined }
                _ => return Ok(None),
            },
            (Own::Shut, "получитьнастройки" | "getsettings") => {
                let v = crate::plain::new("настройкиблокировкиаутентификации", &[])?.unwrap_or(Value::Undefined);
                let (n, d) = crate::users::rule(&self.db)?;
                self.set(&v, "длительностьблокировки", Value::int(d))?;
                self.set(&v, "максимальноеколичествонеуспешныхпопыток", Value::int(n))?;
                v
            }
            (Own::Shut, "установитьнастройки" | "setsettings") => {
                self.admin()?;
                let g = |n: &str| crate::interp::secs(&self.get(need(a, 0)?, n)?);
                crate::users::set_rule(&self.db, g("максимальноеколичествонеуспешныхпопыток")?, g("длительностьблокировки")?)?;
                Value::Undefined
            }
            (Own::Authentication, low) => return self.authentication_call(low, a),
            (Own::Leaks, low) => return self.leaks_call(low, a),
            (Own::App, "получитьрежимосновногоокна" | "getmainwindowmode") => self.window_mode_value(),
            (Own::App, "установитьрежимосновногоокна" | "setmainwindowmode") => self.set_window_mode(need(a, 0)?)?,
            (Own::App, low) => {
                let old = match low { "получитьзаголовок" | "getcaption" => "getclientapplicationcaption", "установитьзаголовок" | "setcaption" => "setclientapplicationcaption", "получитькраткийзаголовок" | "getshortcaption" => "getshortapplicationcaption", "установитькраткийзаголовок" | "setshortcaption" => "setshortapplicationcaption", _ => return Ok(None) };
                return self.builtin(old, &mut a.to_vec()).transpose();
            }
            (Own::Outer(r), low) => return self.outer_call(*r, low, a),
            (Own::Profiles, low) => return self.profiles_call(low, a),
            (Own::Extensions, "выполнитьфоновоезаданиебезрасширений" | "executebackgroundjobwithoutextensions" | "выполнитьфоновоезаданиесрасширениямибазыданных" | "executebackgroundjobwithdatabaseextensions") => { let o = Rc::new(Obj::Job(crate::jobs::Thing::Jobs)); return self.job_call(&o, &crate::jobs::Thing::Jobs, "выполнить", a) }
            (Own::Extensions, low) => return self.extensions_call(low, a),
            (Own::Talks, "использованиедоступно" | "canuse" | "информационнаябазазарегистрирована" | "infobaseregistered") => Value::Bool(false),
            (Own::Talks, "получитьинтеграции" | "getintegrations" | "получитьтипывнешнихсистем" | "getexternalsystemtypes") => none(),
            // a handler waits for what never comes: there is nothing to connect to for that
            (Own::RecordKey(m, k), "пустой" | "isempty") => { let mut y = true; for f in &self.meta(*m).fields { if let Ok(v) = self.get(&Value::Obj(k.0.clone()), &f.low) { y &= v.eq(&crate::db::default(&f.ty)) } } Value::Bool(y) }
            (Own::Talks, n) if ["подключитьобработчик", "отключитьобработчик", "attach", "detach"].iter().any(|p| n.starts_with(p)) => Value::Undefined,
            // a base that is not registered has nothing to tell, and to forget that is no work
            (Own::Talks, "получитьданныерегистрацииинформационнойбазы" | "getinfobaseregistrationdata") => Value::Undefined,
            (Own::Talks, "установитьданныерегистрацииинформационнойбазы" | "setinfobaseregistrationdata") if matches!(need(a, 0)?, Value::Undefined) => Value::Undefined,
            (Own::Talks, _) => return Err("Система взаимодействия не подключена".into()),
            (Own::Search, "получитьрежимполнотекстовогопоиска" | "getfulltextsearchmode") => off("РежимПолнотекстовогоПоиска"),
            (Own::Search, "установитьрежимполнотекстовогопоиска" | "setfulltextsearchmode") => if need(a, 0)?.eq(&off("РежимПолнотекстовогоПоиска")) { Value::Undefined } else { return Err("Полнотекстовый поиск пока не поддерживается".into()) },
            (Own::Search, "датаактуальности" | "updatedate") => Value::Date(0),
            (Own::Search, "индексактуален" | "indextrue") => Value::Bool(false),
            (Own::Search, "получитьмаксимальныйразмериндексируемыхданных" | "getmaxindexeddatasize") => Value::int(0),
            (Own::Search, _) => return Err("Полнотекстовый поиск пока не поддерживается".into()),
            (Own::Vaults, "количество" | "count") => Value::int(0),
            (Own::Vaults, "найти" | "find") | (Own::Policies, "найтипоимени" | "findbyname") => { need(a, 0)?; Value::Undefined }
            (Own::Vaults, "добавить" | "add") => return Err("Внешние хранилища двоичных данных пока не поддерживаются".into()),
            // there is one rule for all: that of the base
            (Own::Policies, "проверитьсоответствиепароляполитике" | "checkpasswordcompliancewithpolicy") => {
                let p = self.text(need(a, 0)?)?;
                let name = match a.get(2) { Some(u @ Value::Obj(_)) => self.get(u, "имя").and_then(|n| self.text(&n)).unwrap_or_default(), _ => String::new() };
                Value::obj(Obj::Array(RefCell::new(match self.password_fits(&name, &p) { Ok(()) => vec![], Err(x) => vec![Value::Sys("РезультатПроверкиСоответствияПароляПолитике".into(), if x.starts_with("Пароль короче") { "НеСоответствуетТребованиямМинимальнойДлины" } else if x.starts_with("Пароль есть в списке") { "НеСоответствуетТребованиямПроверкиРаскрытия" } else { "НеСоответствуетТребованиямСложности" }.into())] })))
            }
            (Own::Policies, "создатьполитику" | "createpolicy") => return Err("Политики паролей пока не поддерживаются".into()),
            _ => return Ok(None),
        }))
    }
    /// `ОкноКлиентскогоПриложения`: a tab of our window with its form, or the first page.
    pub(crate) fn window_of(&self, f: Option<&Rc<Obj>>) -> Res {
        let title = f.map(|f| crate::form::form(f).items.borrow()[0].title.clone()).unwrap_or_default();
        crate::builtins::props("ОкноКлиентскогоПриложения", vec![("Заголовок", Value::str(&title)), ("Основное", Value::Bool(f.is_none())), ("НачальнаяСтраница", Value::Bool(f.is_none())), ("Содержимое", list(f.map(|f| Value::Obj(f.clone())).into_iter().collect()))])
    }
    pub(crate) fn window_call(&self, w: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        Ok(Some(match low {
            "активизировать" | "activate" => Value::Undefined,
            "получитьнавигационнуюссылку" | "geturl" => match self.nth(&self.get(&Value::Obj(w.clone()), "содержимое")?, 0)? { Some(Value::Obj(f)) => Value::str(&self.form_link(&f).unwrap_or_default()), _ => Value::str("e1cib/navigationpoint/startpage") },
            _ => return Ok(None),
        }))
    }
    /// Objects with this value in one of the attributes that the criterion names.
    fn holders(&self, name: &str, v: &Value) -> Res<Vec<Value>> {
        let p = self.cfg.root.join("FilterCriteria").join(format!("{name}.xml"));
        let t = crate::meta::read(&p)?;
        let d = crate::meta::parse(&p, &t)?;
        let mut out: Vec<Value> = vec![];
        for i in d.descendants().filter(|n| n.tag_name().name() == "Content").flat_map(|c| c.children()).filter_map(|c| c.text().or_else(|| child(c, "Item").and_then(|i| i.text()))) {
            // `Document.X.Attribute.Y`, `Document.X.TabularSection.T.Attribute.Y`, `Document.X.StandardAttribute.Y`
            let w: Vec<&str> = i.trim().split('.').collect();
            let Some(m) = w.first().and_then(|k| Kind::by_tag(k)).and_then(|k| self.cfg.find(k, &w.get(1)?.to_lowercase())) else { continue };
            let o = self.meta(m);
            let (tab, field) = match w[2..] { [_, f] => (None, f), [_, t, _, f] => (Some(t), f), _ => continue };
            let low = field.to_lowercase();
            let fields = match tab { None => Some(&o.fields), Some(t) => o.tabs.iter().find(|x| x.low == t.to_lowercase()).map(|t| &t.fields) };
            let Some(f) = fields.and_then(|f| f.iter().find(|f| f.low == low || f.role != crate::meta::Role::Attr && crate::meta::std_en(&f.low) == Some(field))) else { continue };
            // a value of a type that the field never holds
            if !f.ty.any && !matches!(v, Value::Ref(m, _) if f.ty.refs.contains(m)) && matches!(v, Value::Ref(..)) { continue }
            let q = format!("ВЫБРАТЬ РАЗЛИЧНЫЕ Т.Ссылка ИЗ {}.{}{} КАК Т ГДЕ Т.{} = &Значение", o.kind.ru(), o.name, tab.map(|t| format!(".{t}")).unwrap_or_default(), f.name);
            let s = RefCell::new(vec![]);
            crate::interp::struct_put(&s, "Значение", v.clone())?;
            for r in self.query(&q, &Rc::new(Obj::Struct(s)))? { for r in r.rows.iter() { if !out.iter().any(|x| x.eq(&r[0])) { out.push(r[0].clone()) } } }
        }
        Ok(out)
    }
}
