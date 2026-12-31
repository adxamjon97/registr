//! `Метаданные`: the description of the configuration for its modules.
//! An object of metadata is a plain value with its full name, `Справочник.Товары.Реквизит.Цена`, so equal ones are equal.
use crate::text::Text;
use crate::interp::{Interp, Res};
use crate::meta_xml::{given_tab, property_value};
use crate::meta::{Field, Kind, Role, Tab, child, txt};
use crate::objects::Obj;
use crate::value::Value;

pub const META: &str = "ОбъектМетаданных";
/// `Метаданные.СвойстваОбъектов`: values of properties to compare with.
const PROPERTIES: &str = "СвойстваОбъектов";
/// Objects the runtime itself does not use, by the folder of the dump: the word of the full name, the tag, the Russian name of the collection.
pub(crate) const OTHERS: &[(&str, &str, &str, &str)] = &[
    ("Languages", "Язык", "Language", "языки"), ("Roles", "Роль", "Role", "роли"), ("CommonModules", "ОбщийМодуль", "CommonModule", "общиемодули"), ("CommonForms", "ОбщаяФорма", "CommonForm", "общиеформы"), ("CommonTemplates", "ОбщийМакет", "CommonTemplate", "общиемакеты"),
    ("CommonPictures", "ОбщаяКартинка", "CommonPicture", "общиекартинки"), ("CommonCommands", "ОбщаяКоманда", "CommonCommand", "общиекоманды"), ("CommonAttributes", "ОбщийРеквизит", "CommonAttribute", "общиереквизиты"), ("Subsystems", "Подсистема", "Subsystem", "подсистемы"),
    ("SessionParameters", "ПараметрСеанса", "SessionParameter", "параметрысеанса"), ("FunctionalOptions", "ФункциональнаяОпция", "FunctionalOption", "функциональныеопции"), ("DefinedTypes", "ОпределяемыйТип", "DefinedType", "определяемыетипы"), ("EventSubscriptions", "ПодпискаНаСобытие", "EventSubscription", "подпискинасобытия"),
    ("ScheduledJobs", "РегламентноеЗадание", "ScheduledJob", "регламентныезадания"), ("StyleItems", "ЭлементСтиля", "StyleItem", "элементыстиля"), ("HTTPServices", "HTTPСервис", "HTTPService", "httpсервисы"), ("WebServices", "WebСервис", "WebService", "webсервисы"), ("DocumentNumerators", "НумераторДокументов", "DocumentNumerator", "нумераторыдокументов"),
    ("CommandGroups", "ГруппаКоманд", "CommandGroup", "группыкоманд"), ("FunctionalOptionsParameters", "ПараметрФункциональныхОпций", "FunctionalOptionsParameter", "параметрыфункциональныхопций"), ("FilterCriteria", "КритерийОтбора", "FilterCriterion", "критерииотбора"), ("SettingsStorages", "ХранилищеНастроек", "SettingsStorage", "хранилищанастроек"),
    ("XDTOPackages", "ПакетXDTO", "XDTOPackage", "пакетыxdto"), ("WSReferences", "WSСсылка", "WSReference", "wsссылки"), ("Styles", "Стиль", "Style", "стили"), ("Interfaces", "Интерфейс", "Interface", "интерфейсы"), ("ExternalDataSources", "ВнешнийИсточникДанных", "ExternalDataSource", "внешниеисточникиданных"),
    ("IntegrationServices", "СервисИнтеграции", "IntegrationService", "сервисыинтеграции"), ("Bots", "Бот", "Bot", "боты"), ("WebSocketClients", "WebSocketКлиент", "WebSocketClient", "websocketклиенты"),
];
/// Parts of an object: the word, the English one, both names of the collection.
pub(crate) const PARTS: [(&str, &str, &str, &str); 19] = [("Реквизит", "Attribute", "реквизиты", "attributes"), ("Измерение", "Dimension", "измерения", "dimensions"), ("Ресурс", "Resource", "ресурсы", "resources"), ("СтандартныйРеквизит", "StandardAttribute", "стандартныереквизиты", "standardattributes"),
    ("ЗначениеПеречисления", "EnumValue", "значенияперечисления", "enumvalues"), ("Форма", "Form", "формы", "forms"), ("Макет", "Template", "макеты", "templates"),
    ("Команда", "Command", "команды", "commands"), ("Графа", "Column", "графы", "columns"), ("РеквизитАдресации", "AddressingAttribute", "реквизитыадресации", "addressingattributes"), ("ПризнакУчета", "AccountingFlag", "признакиучета", "accountingflags"), ("ПризнакУчетаСубконто", "ExtDimensionAccountingFlag", "признакиучетасубконто", "extdimensionaccountingflags"),
    ("Операция", "Operation", "операции", "operations"), ("Параметр", "Parameter", "параметры", "parameters"), ("ШаблонURL", "URLTemplate", "шаблоныurl", "urltemplates"), ("Метод", "Method", "методы", "methods"), ("Подсистема", "Subsystem", "подсистемы", "subsystems"),
    ("СтандартнаяТабличнаяЧасть", "StandardTabularSection", "стандартныетабличныечасти", "standardtabularsections"), ("КаналСервисаИнтеграции", "IntegrationServiceChannel", "каналысервисаинтеграции", "integrationservicechannels")];
pub fn value(path: &str) -> Value { Value::Sys(META.into(), path.into()) }
pub fn names(dir: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "xml")).filter_map(|p| Some(p.file_stem()?.to_string_lossy().into_owned())).collect();
    v.sort();
    v
}
/// The name of the language of a configuration that has this code.
pub(crate) fn language(root: &std::path::Path, code: &str) -> Option<String> {
    if code.is_empty() { return None }
    names(&root.join("Languages")).into_iter().find(|n| {
        let p = root.join("Languages").join(format!("{n}.xml"));
        let Ok(t) = crate::meta::read(&p) else { return false };
        crate::meta::parse(&p, &t).is_ok_and(|d| d.descendants().any(|n| n.tag_name().name() == "LanguageCode" && n.text().is_some_and(|t| t.trim().eq_ignore_ascii_case(code))))
    })
}
/// Languages of a configuration: the code and what people call it, the main one first.
pub fn languages(cfg: &crate::meta::Config) -> Vec<(String, String)> {
    let mut l: Vec<(String, String)> = names(&cfg.root.join("Languages")).into_iter().filter_map(|n| {
        let p = cfg.root.join("Languages").join(format!("{n}.xml"));
        let t = crate::meta::read(&p).ok()?;
        let d = crate::meta::parse(&p, &t).ok()?;
        let code = d.descendants().find(|n| n.tag_name().name() == "LanguageCode")?.text()?.trim().to_lowercase();
        let shown = d.descendants().find(|n| n.tag_name().name() == "Synonym").map(|s| crate::meta::words(s, &cfg.lang)).filter(|t| !t.is_empty());
        Some((code, shown.unwrap_or(n)))
    }).collect();
    l.sort_by_key(|x| (!x.0.eq_ignore_ascii_case(&cfg.lang), x.1.to_lowercase()));
    l
}
/// A part of an object by its full name.
enum Part<'a> { Whole, Field(&'a Field), Table(&'a Tab), Value(&'a str), Other }

impl Interp {
    pub(crate) fn meta_value(&self, m: usize) -> Value { value(&self.path_of(m)) }
    /// The full name: a recalculation stands under its register.
    fn path_of(&self, m: usize) -> String {
        let o = self.meta(m);
        match (o.kind, o.name.split_once('.')) { (Kind::Recalc, Some((r, n))) => format!("{}.{r}.{}.{n}", Kind::Calc.ru(), o.kind.ru()), _ => format!("{}.{}", o.word(), o.name) }
    }
    /// The metadata object of a full name, `Справочник.Товары`.
    pub(crate) fn meta_by_path(&self, path: &str) -> Option<usize> { let p: Vec<&str> = path.split('.').collect(); self.meta_of(&p) }
    fn meta_of(&self, path: &[&str]) -> Option<usize> {
        if let [r, n, "Перерасчет", x, ..] = path { return (*r == Kind::Calc.ru()).then(|| self.cfg.find(Kind::Recalc, &format!("{n}.{x}").to_lowercase()))?; }
        if let Some(r) = path[0].starts_with('В').then(|| crate::outer::word(&crate::fast::low(path[0]))).flatten() { return self.outer_by(r, &crate::fast::low(path.get(1)?)) }
        self.cfg.find(Kind::ALL.into_iter().find(|k| k.ru() == path[0]).or_else(|| Kind::by_word(&crate::fast::low(path[0])))?, &crate::fast::low(path.get(1)?)) }
    fn part(&self, m: usize, p: &[&str]) -> Part<'_> {
        let o = self.meta(m);
        match if o.kind == Kind::Recalc { &p[2..] } else { p } {
            [_, _] => Part::Whole,
            [_, _, "ТабличнаяЧасть" | "СтандартнаяТабличнаяЧасть", t] => o.tabs.iter().find(|x| x.name == *t).map_or(Part::Other, Part::Table),
            [_, _, "ТабличнаяЧасть" | "СтандартнаяТабличнаяЧасть", t, _, f] => o.tabs.iter().find(|x| x.name == *t).and_then(|x| x.fields.iter().find(|x| x.name == *f)).map_or(Part::Other, Part::Field),
            [_, _, "ЗначениеПеречисления", v] => o.values.iter().find(|x| x.0 == *v).map_or(Part::Other, |x| Part::Value(&x.1)),
            [_, _, "Форма" | "Макет" | "Команда" | "Графа", _] => Part::Other,
            [_, _, _, f] => o.fields.iter().find(|x| x.name == *f).map_or(Part::Other, Part::Field),
            _ => Part::Other,
        }
    }
    fn meta_list(v: impl Iterator<Item = String>) -> Value { Value::obj(Obj::MetaList(v.collect())) }
    /// The collection of parts of an object, or `None`.
    fn parts(&self, m: usize, low: &str) -> Option<Value> {
        let o = self.meta(m);
        let at = self.path_of(m);
        if matches!(low, "перерасчеты" | "recalculations") && o.kind == Kind::Calc { return Some(Self::meta_list((0..self.cfg.objects.len()).filter(|i| self.meta(*i).recalc.as_ref().is_some_and(|r| r.register == m)).map(|i| self.path_of(i)))) }
        if matches!(low, "табличныечасти" | "tabularsections") { return Some(Self::meta_list(o.tabs.iter().filter(|t| !given_tab(o.kind, &t.name)).map(|t| format!("{at}.ТабличнаяЧасть.{}", t.name)))) }
        if matches!(low, "вводитсянаосновании" | "basedon") { return Some(Self::meta_list(self.cfg.objects.iter().enumerate().filter(|x| x.1.makes.contains(&m)).map(|x| self.path_of(x.0)))) }
        if matches!(low, "движения" | "registerrecords") && o.kind == Kind::Document { return Some(Self::meta_list(o.registers.iter().map(|r| { let r = self.meta(*r); format!("{}.{}", r.kind.ru(), r.name) }))) }
        let p = PARTS.iter().find(|p| p.2 == low || p.3 == low)?;
        let of = |r: Role| Some(Self::meta_list(o.fields.iter().filter(|f| f.role == r).map(|f| format!("{at}.{}.{}", p.0, f.name))));
        match p.0 {
            // a common attribute is a field of the object, but not one of its own
            "Реквизит" => { let common = self.names_in(&self.cfg.root.join("CommonAttributes")); Some(Self::meta_list(o.fields.iter().filter(|f| f.role == Role::Attr && !common.contains(&f.name)).map(|f| format!("{at}.{}.{}", p.0, f.name)))) } "Измерение" => of(Role::Dim), "Ресурс" => of(Role::Res), "СтандартныйРеквизит" => { let mark = o.kind.stored() && o.field("имяпредопределенныхданных").is_some(); Some(Self::meta_list(o.fields.iter().filter(|f| f.role == Role::Std).map(|f| &*f.name).chain(mark.then_some("Предопределенный")).map(|f| format!("{at}.{}.{f}", p.0)))) }
            "ЗначениеПеречисления" => (o.kind == Kind::Enum).then(|| Self::meta_list(o.values.iter().map(|v| format!("{at}.{}.{}", p.0, v.0)))),
            "СтандартнаяТабличнаяЧасть" => matches!(o.kind, Kind::Accounts | Kind::CalcTypes).then(|| Self::meta_list(o.tabs.iter().filter(|t| given_tab(o.kind, &t.name)).map(|t| format!("{at}.{}.{}", p.0, t.name)))),
            w if !matches!(w, "Форма" | "Макет") => self.told_parts(&at, p.1).map(|v| Self::meta_list(v.into_iter().map(|n| format!("{at}.{w}.{n}")))),
            w => Some(Self::meta_list(self.names_in(&o.dir.join(if w == "Форма" { "Forms" } else { "Templates" })).iter().map(|n| format!("{at}.{w}.{n}")))),
        }
    }
    /// A property from the file of an object the runtime does not keep.
    pub(crate) fn from_file(&self, folder: &str, name: &str, tag: &str) -> Option<String> {
        let p = self.cfg.root.join(folder).join(format!("{name}.xml"));
        let t = crate::meta::read(&p).ok()?;
        let d = crate::meta::parse(&p, &t).ok()?;
        let n = d.root_element().children().find(|c| c.is_element())?;
        let n = child(n, "Properties")?;
        Some(if tag == "Synonym" { child(n, tag).map(|s| self.cfg.say(s)).unwrap_or_default() } else { txt(n, tag) })
    }
    /// `None`: there is no such property.
    pub(crate) fn meta_get(&self, path: &str, low: &str) -> Res<Option<Value>> {
        if let Some(v) = self.described.said.borrow().get(path).and_then(|m| m.get(low)) { return Ok(v.clone()) }
        let v = self.meta_find(path, low)?;
        // what nobody can change is kept; jobs may be told apart from the description
        let lasting = match &v { None | Some(Value::Str(_) | Value::Num(_) | Value::Bool(_) | Value::Sys(..)) => true, Some(Value::Obj(o)) => matches!(**o, Obj::MetaList(_) | Obj::Types(_)), _ => false };
        if lasting && !path.starts_with("РегламентноеЗадание.") {
            let mut said = self.described.said.borrow_mut();
            if said.len() >= 20_000 { said.clear() }
            said.entry(path.into()).or_default().insert(low.into(), v.clone());
        }
        Ok(v)
    }
    fn meta_find(&self, path: &str, low: &str) -> Res<Option<Value>> {
        if path.is_empty() {
            let of_config = |tag: &str| self.from_file("", "Configuration", tag).unwrap_or_default();
            if let Some(k) = Kind::ALL.into_iter().find(|k| k.plural() == low || crate::fast::is(k.folder(), low)) { return Ok(Some(Self::meta_list(self.cfg.objects.iter().filter(|o| o.kind == k).map(|o| format!("{}.{}", k.ru(), o.name))))) }
            if let Some(o) = OTHERS.iter().find(|o| o.3 == low || crate::fast::is(o.0, low)) { return Ok(Some(Self::meta_list(self.names_in(&self.cfg.root.join(o.0)).iter().map(|n| format!("{}.{n}", o.1))))) }
            if matches!(low, "свойстваобъектов" | "objectproperties") { return Ok(Some(value(PROPERTIES))) }
            return Ok(Some(match low {
                "имя" | "name" => Value::str(&of_config("Name")), "синоним" | "synonym" => Value::str(&of_config("Synonym")), "версия" | "version" => Value::str(&of_config("Version")), "поставщик" | "vendor" => Value::str(&of_config("Vendor")),
                "основнойязык" | "defaultlanguage" => { let l = of_config("DefaultLanguage"); value(&format!("Язык.{}", l.rsplit('.').next().unwrap_or(""))) }
                _ => return self.told_get("", low),
            }))
        }
        let p: Vec<&str> = path.split('.').collect();
        if p[0] == PROPERTIES { return Ok(property_value(p.get(1).copied(), low)) }
        let name = p.last().copied().unwrap_or("");
        let Some(m) = self.meta_of(&p) else {
            let Some(o) = OTHERS.iter().find(|o| o.1 == p[0]) else { return Ok(None) };
            if matches!(low, "имя" | "name") { return Ok(Some(Value::str(name))) }
            if let Some(v) = (o.0 == "ScheduledJobs").then(|| self.job_meta_get(name, low)).flatten() { return Ok(Some(v)) }
            // parts of parts: a method of a template of an address
            if let Some(w) = PARTS.iter().find(|w| w.2 == low || w.3 == low) {
                if let Some(v) = self.told_parts(path, w.1) { return Ok(Some(Self::meta_list(v.into_iter().map(|n| format!("{path}.{}.{n}", w.0))))) }
            }
            return self.told_get(path, low);
        };
        let o = self.meta(m);
        let part = self.part(m, &p);
        Ok(Some(match (low, &part) {
            ("имя" | "name", _) => Value::str(name),
            // of its own fields the runtime keeps only types
            ("синоним" | "synonym" | "проверказаполнения" | "fillchecking", Part::Field(f)) if f.role == Role::Std => return self.told_get(path, low),
            ("синоним" | "synonym", _) => Value::str(match &part { Part::Whole => &o.synonym, Part::Field(f) => &f.title, Part::Table(t) => &t.title, Part::Value(s) => s, Part::Other => return self.told_get(path, low) }),
            ("тип" | "type", Part::Other) if p[2..] == ["СтандартныйРеквизит", "Предопределенный"] => Value::obj(Obj::Types(crate::meta::Ty::boolean())),
            ("тип" | "type", Part::Field(f)) => Value::obj(Obj::Types(f.ty.clone())),
            ("тип" | "type", Part::Whole) if o.kind == Kind::Constant => Value::obj(Obj::Types(o.fields[0].ty.clone())),
            ("тип" | "type", Part::Whole) if o.kind == Kind::Chart => Value::obj(Obj::Types(o.value_type.clone())),
            ("проверказаполнения" | "fillchecking", Part::Field(f)) => Value::Sys("ПроверкаЗаполнения".into(), if f.required { "ВыдаватьОшибку" } else { "НеПроверять" }.into()),
            ("длинакода" | "codelength" | "длинаномера" | "numberlength", Part::Whole) => Value::int(o.code_len as i64),
            ("автонумерация" | "autonumbering", Part::Whole) => Value::Bool(o.autonumber),
            ("оперативноепроведение" | "realtimeposting", Part::Whole) if o.kind == Kind::Document => Value::Sys("ОперативноеПроведение".into(), if o.live { "Разрешить" } else { "Запретить" }.into()),
            ("реквизиты" | "attributes", Part::Table(t)) => Self::meta_list(t.fields.iter().filter(|f| f.role != Role::Std).map(|f| format!("{path}.Реквизит.{}", f.name))),
            ("стандартныереквизиты" | "standardattributes", Part::Table(t)) => Self::meta_list(t.fields.iter().filter(|f| f.role == Role::Std).map(|f| format!("{path}.СтандартныйРеквизит.{}", f.name))),
            (_, Part::Whole) => return if let Some(v) = self.parts(m, low) { Ok(Some(v)) } else { self.told_get(path, low) },
            _ => return self.told_get(path, low),
        }))
    }
    pub(crate) fn meta_call(&self, path: &str, low: &str, a: &[Value]) -> Res<Option<Value>> {
        Ok(Some(match low {
            "полноеимя" | "fullname" => Value::str(path),
            "представление" | "presentation" => { let s = match self.meta_get(path, "синоним")? { Some(s) => self.text(&s)?, None => String::new() }; Value::str(if s.is_empty() { path.rsplit('.').next().unwrap_or("") } else { &s }) }
            "родитель" | "parent" => { let p: Vec<&str> = path.split('.').collect(); value(&p[..p.len().saturating_sub(2)].join(".")) }
            "найтипополномуимени" | "findbyfullname" if path.is_empty() => {
                let t = self.text(a.first().ok_or("Недостаточно фактических параметров")?)?;
                self.full_name(&t).map_or(Value::Undefined, |p| value(&p))
            }
            "найтипотипу" | "findbytype" if path.is_empty() => match a.first() {
                Some(Value::Type(t)) => { let t = t.split_once('.').unwrap_or((t, "")); (0..self.cfg.objects.len()).find(|i| { let o = self.meta(*i); o.low == t.1 && t.0.starts_with(&o.kind.ru().to_lowercase()) }).or_else(|| ["внешнийотчет", "внешняяобработка"].iter().find(|w| t.0.starts_with(**w)).and_then(|w| self.object_by(w, t.1))).map_or(Value::Undefined, |i| self.meta_value(i)) }
                _ => return Err("Нужен тип".into()),
            },
            "получитьименапредопределенных" | "getpredefinednames" if path.matches('.').count() == 1 => match path.split_once('.').and_then(|(k, n)| self.cfg.find(Kind::by_word(&k.to_lowercase())?, &n.to_lowercase())) {
                Some(m) => Value::obj(Obj::Array(std::cell::RefCell::new(self.meta(m).values.iter().map(|v| Value::str(&v.0)).collect()))), None => return Ok(None),
            },
            "содержит" | "contains" if path.is_empty() => Value::Bool(matches!(a.first(), Some(Value::Sys(k, _)) if &**k == META)),
            "расширениеконфигурации" | "configurationextension" if !path.is_empty() => self.brought_by(path)?,
            _ => return Ok(None),
        }))
    }
    /// The name as this module writes it: names of kinds and parts in Russian, the rest as in the configuration.
    pub(crate) fn full_name(&self, t: &str) -> Option<Text> {
        if let Some(n) = self.described.named.borrow().get(t) { return n.clone() }
        let n: Option<Text> = self.full_name_of(t).map(Into::into);
        let mut named = self.described.named.borrow_mut();
        if named.len() >= 50_000 { named.clear() }
        named.insert(t.into(), n.clone());
        n
    }
    fn full_name_of(&self, t: &str) -> Option<String> {
        let p: Vec<String> = t.split('.').map(|s| crate::fast::low(s.trim())).collect();
        let k = Kind::ALL.into_iter().find(|k| crate::fast::is(k.ru(), &p[0]) || crate::fast::is(k.tag(), &p[0]));
        let outer = crate::outer::word(&p[0]).and_then(|r| self.outer_by(r, p.get(1)?));
        let mut at = if let Some(m) = outer { self.path_of(m) } else { match k {
            Some(k) => { let o = self.meta(self.cfg.find(k, p.get(1)?)?); format!("{}.{}", k.ru(), o.name) }
            None => { let n = p.get(1)?; let o = OTHERS.iter().find(|o| crate::fast::is(o.1, &p[0]) || crate::fast::is(o.2, &p[0]))?; format!("{}.{}", o.1, { let dir = self.names_in(&self.cfg.root.join(o.0)); dir.iter().find(|x| crate::fast::is(x, n))?.clone() }) }
        } };
        for x in p[2..].chunks(2) {
            let list = match &*x[0] { "табличнаячасть" | "tabularsection" => "табличныечасти", "перерасчет" | "recalculation" => "перерасчеты", w => PARTS.iter().find(|p| crate::fast::is(p.0, w) || crate::fast::is(p.1, w))?.2 };
            let Value::Obj(l) = self.meta_get(&at, list).ok()?? else { return None };
            let Obj::MetaList(l) = &*l else { return None };
            let n = x.get(1)?;
            let Some(Value::Sys(_, p)) = in_list(l, n) else { return None };
            at = p.to_string();
        }
        Some(at)
    }
    pub(crate) fn meta_list_call(&self, l: &[String], low: &str, a: &[Value]) -> Res<Option<Value>> {
        Ok(Some(match low {
            "количество" | "count" => Value::int(l.len() as i64),
            "найти" | "find" if matches!(a.first(), Some(Value::Sys(k, _)) if &**k == META) => l.iter().find(|x| matches!(a.first(), Some(Value::Sys(_, p)) if same(x, p))).map_or(Value::Undefined, |x| value(x)),
            "найти" | "find" => { let n = self.text(a.first().ok_or("Недостаточно фактических параметров")?)?.to_lowercase(); in_list(l, &n).unwrap_or(Value::Undefined) }
            "получить" | "get" => l.get(crate::interp::idx(a.first().ok_or("Недостаточно фактических параметров")?)?).map(|p| value(p)).ok_or("Индекс за границами")?,
            "содержит" | "contains" => Value::Bool(matches!(a.first(), Some(Value::Sys(k, p)) if &**k == META && l.iter().any(|x| same(x, p)))),
            "индекс" | "indexof" => Value::int(l.iter().position(|x| matches!(a.first(), Some(Value::Sys(_, p)) if **x == **p)).map_or(-1, |i| i as i64)),
            _ => return Ok(None),
        }))
    }
}
/// The full name as files of roles have it, in lower case: `catalog.товары.attribute.цена`. The configuration itself: `configuration.`.
pub(crate) fn english(path: &str) -> Option<String> {
    if path.is_empty() { return Some("configuration.".into()); }
    let p: Vec<&str> = path.split('.').collect();
    let k = Kind::ALL.into_iter().find(|k| k.ru() == p[0]).map(|k| k.tag()).or_else(|| OTHERS.iter().find(|o| o.1 == p[0]).map(|o| o.2))?;
    let mut out = format!("{k}.{}", p.get(1)?);
    for x in p[2..].chunks(2) {
        let [w, n] = x else { return None };
        let w = if *w == "ТабличнаяЧасть" { "TabularSection" } else { PARTS.iter().find(|x| x.0 == *w)?.1 };
        let low = crate::fast::low(n);
        out += &format!(".{w}.{}", if w == "StandardAttribute" { crate::meta::std_en(&low).unwrap_or(&low) } else { &low });
    }
    Some(crate::fast::low(&out))
}
/// An element of a collection by its name in lower case; what the platform itself gives has an English one, too.
pub(crate) fn in_list(l: &[String], low: &str) -> Option<Value> {
    let by = |low: &str| l.iter().find(|p| p.rsplit('.').next().is_some_and(|n| crate::fast::is(n, low))).map(|p| value(p));
    by(low).or_else(|| if l.first()?.contains(".СтандартныйРеквизит.") { by(crate::meta::std_ru(low)?) } else { None })
}
/// Whether an element of a collection is this object, or says something of it: `ПланОбмена.Филиалы.ЭлементСостава.Справочник:Товары`.
fn same(x: &str, p: &str) -> bool { x == p || x.split_once(".ЭлементСостава.").is_some_and(|x| x.1.split(':').eq(p.split('.'))) }
/// Names of types a module may write in English.
pub fn type_name(t: &str) -> String {
    let low = crate::fast::low(t.trim());
    if let Some((k, n)) = low.split_once('.') {
        for (en, ru) in [("recordsetmanager", "менеджерзаписи"), ("recordmanager", "менеджерзаписи"), ("recordset", "наборзаписей"), ("recordkey", "ключзаписи"), ("valuemanager", "менеджерзначения"), ("tabularsection", "табличнаячасть"), ("manager", "менеджер"), ("object", "объект"), ("ref", "ссылка")] {
            if let Some(k) = k.strip_suffix(en).and_then(|k| Kind::ALL.into_iter().find(|x| crate::fast::is(x.tag(), k))) { return format!("{}{ru}.{n}", k.ru().to_lowercase()) }
        }
        return low;
    }
    // tables of a form are the same tables here
    const SHOWN: [(&str, &str); 8] = [("данныеформыколлекция", "таблицазначений"), ("formdatacollection", "таблицазначений"), ("данныеформыдерево", "деревозначений"), ("formdatatree", "деревозначений"), ("данныеформыэлементколлекции", "строкатаблицызначений"), ("formdatacollectionitem", "строкатаблицызначений"), ("данныеформыэлементдерева", "строкадеревазначений"), ("formdatatreeitem", "строкадеревазначений")];
    if let Some(x) = SHOWN.iter().find(|x| x.0 == low) { return x.1.into() }
    const SIMPLE: [(&str, &str); 28] = [("formdatastructure", "данныеформыструктура"), ("formdatastructureandcollection", "данныеформыструктурасколлекцией"), ("string", "строка"), ("number", "число"), ("date", "дата"), ("boolean", "булево"), ("undefined", "неопределено"), ("type", "тип"), ("array", "массив"), ("structure", "структура"), ("map", "соответствие"), ("keyandvalue", "ключизначение"), ("valuetable", "таблицазначений"), ("valuetablerow", "строкатаблицызначений"),
        ("valuetree", "деревозначений"), ("valuetreerow", "строкадеревазначений"), ("valuelist", "списокзначений"), ("typedescription", "описаниетипов"), ("spreadsheetdocument", "табличныйдокумент"), ("textdocument", "текстовыйдокумент"), ("query", "запрос"), ("queryresult", "результатзапроса"), ("color", "цвет"), ("font", "шрифт"), ("picture", "картинка"), ("pointintime", "моментвремени"), ("boundary", "граница"), ("datacompositionfield", "полекомпоновкиданных")];
    SIMPLE.iter().find(|x| x.0 == low).map(|x| x.1).or_else(|| crate::wire::type_ru(&low)).map_or_else(|| low.clone(), Into::into)
}
