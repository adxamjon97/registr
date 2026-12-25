//! `Метаданные`: the description of the configuration for its modules.
//! An object of metadata is a plain value with its full name, `Справочник.Товары.Реквизит.Цена`, so equal ones are equal.
use crate::interp::{Interp, Res};
use crate::meta::{Field, Kind, Role, Tab, child, txt, words};
use crate::objects::Obj;
use crate::value::Value;

pub const META: &str = "ОбъектМетаданных";
/// Objects the runtime itself does not use, by the folder of the dump: the word of the full name, the tag, the Russian name of the collection.
const OTHERS: &[(&str, &str, &str, &str)] = &[
    ("Languages", "Язык", "Language", "языки"), ("Roles", "Роль", "Role", "роли"), ("CommonModules", "ОбщийМодуль", "CommonModule", "общиемодули"), ("CommonForms", "ОбщаяФорма", "CommonForm", "общиеформы"), ("CommonTemplates", "ОбщийМакет", "CommonTemplate", "общиемакеты"),
    ("CommonPictures", "ОбщаяКартинка", "CommonPicture", "общиекартинки"), ("CommonCommands", "ОбщаяКоманда", "CommonCommand", "общиекоманды"), ("CommonAttributes", "ОбщийРеквизит", "CommonAttribute", "общиереквизиты"), ("Subsystems", "Подсистема", "Subsystem", "подсистемы"),
    ("SessionParameters", "ПараметрСеанса", "SessionParameter", "параметрысеанса"), ("FunctionalOptions", "ФункциональнаяОпция", "FunctionalOption", "функциональныеопции"), ("DefinedTypes", "ОпределяемыйТип", "DefinedType", "определяемыетипы"), ("EventSubscriptions", "ПодпискаНаСобытие", "EventSubscription", "подпискинасобытия"),
    ("ScheduledJobs", "РегламентноеЗадание", "ScheduledJob", "регламентныезадания"), ("StyleItems", "ЭлементСтиля", "StyleItem", "элементыстиля"), ("HTTPServices", "HTTPСервис", "HTTPService", "httpсервисы"), ("WebServices", "WebСервис", "WebService", "webсервисы"), ("DocumentNumerators", "НумераторДокументов", "DocumentNumerator", "нумераторыдокументов"),
];
/// Parts of an object: the word, the English one, both names of the collection.
const PARTS: [(&str, &str, &str, &str); 7] = [("Реквизит", "Attribute", "реквизиты", "attributes"), ("Измерение", "Dimension", "измерения", "dimensions"), ("Ресурс", "Resource", "ресурсы", "resources"), ("СтандартныйРеквизит", "StandardAttribute", "стандартныереквизиты", "standardattributes"),
    ("ЗначениеПеречисления", "EnumValue", "значенияперечисления", "enumvalues"), ("Форма", "Form", "формы", "forms"), ("Макет", "Template", "макеты", "templates")];
pub fn value(path: &str) -> Value { Value::Sys(META.into(), path.into()) }
pub(crate) fn names(dir: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "xml")).filter_map(|p| Some(p.file_stem()?.to_string_lossy().into_owned())).collect();
    v.sort();
    v
}
/// A part of an object by its full name.
enum Part<'a> { Whole, Field(&'a Field), Table(&'a Tab), Value(&'a str), Other }

impl Interp {
    pub(crate) fn meta_value(&self, m: usize) -> Value { value(&self.path_of(m)) }
    /// The full name: a recalculation stands under its register.
    fn path_of(&self, m: usize) -> String {
        let o = self.meta(m);
        match (o.kind, o.name.split_once('.')) { (Kind::Recalc, Some((r, n))) => format!("{}.{r}.{}.{n}", Kind::Calc.ru(), o.kind.ru()), _ => format!("{}.{}", o.kind.ru(), o.name) }
    }
    /// The metadata object of a full name, `Справочник.Товары`.
    pub(crate) fn meta_by_path(&self, path: &str) -> Option<usize> { let p: Vec<&str> = path.split('.').collect(); self.meta_of(&p) }
    fn meta_of(&self, path: &[&str]) -> Option<usize> {
        if let [r, n, "Перерасчет", x, ..] = path { return (*r == Kind::Calc.ru()).then(|| self.cfg.find(Kind::Recalc, &format!("{n}.{x}").to_lowercase()))?; }
        self.cfg.find(Kind::by_word(&path.first()?.to_lowercase())?, &path.get(1)?.to_lowercase()) }
    fn part(&self, m: usize, p: &[&str]) -> Part<'_> {
        let o = self.meta(m);
        match if o.kind == Kind::Recalc { &p[2..] } else { p } {
            [_, _] => Part::Whole,
            [_, _, "ТабличнаяЧасть", t] => o.tabs.iter().find(|x| x.name == *t).map_or(Part::Other, Part::Table),
            [_, _, "ТабличнаяЧасть", t, _, f] => o.tabs.iter().find(|x| x.name == *t).and_then(|x| x.fields.iter().find(|x| x.name == *f)).map_or(Part::Other, Part::Field),
            [_, _, "ЗначениеПеречисления", v] => o.values.iter().find(|x| x.0 == *v).map_or(Part::Other, |x| Part::Value(&x.1)),
            [_, _, "Форма" | "Макет", _] => Part::Other,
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
        if matches!(low, "табличныечасти" | "tabularsections") { return Some(Self::meta_list(o.tabs.iter().map(|t| format!("{at}.ТабличнаяЧасть.{}", t.name)))) }
        if matches!(low, "движения" | "registerrecords") && o.kind == Kind::Document { return Some(Self::meta_list(o.registers.iter().map(|r| { let r = self.meta(*r); format!("{}.{}", r.kind.ru(), r.name) }))) }
        let p = PARTS.iter().find(|p| p.2 == low || p.3 == low)?;
        let of = |r: Role| Some(Self::meta_list(o.fields.iter().filter(|f| f.role == r).map(|f| format!("{at}.{}.{}", p.0, f.name))));
        match p.0 {
            "Реквизит" => of(Role::Attr), "Измерение" => of(Role::Dim), "Ресурс" => of(Role::Res), "СтандартныйРеквизит" => of(Role::Std),
            "ЗначениеПеречисления" => (o.kind == Kind::Enum).then(|| Self::meta_list(o.values.iter().map(|v| format!("{at}.{}.{}", p.0, v.0)))),
            w => Some(Self::meta_list(names(&o.dir.join(if w == "Форма" { "Forms" } else { "Templates" })).into_iter().map(|n| format!("{at}.{w}.{n}")))),
        }
    }
    /// A property from the file of an object the runtime does not keep.
    fn from_file(&self, folder: &str, name: &str, tag: &str) -> Option<String> {
        let p = self.cfg.root.join(folder).join(format!("{name}.xml"));
        let t = crate::meta::read(&p).ok()?;
        let d = crate::meta::parse(&p, &t).ok()?;
        let n = d.root_element().children().find(|c| c.is_element())?;
        let n = child(n, "Properties")?;
        Some(if tag == "Synonym" { child(n, tag).map(|s| words(s, &self.cfg.lang)).unwrap_or_default() } else { txt(n, tag) })
    }
    /// `None`: there is no such property.
    pub(crate) fn meta_get(&self, path: &str, low: &str) -> Res<Option<Value>> {
        if path.is_empty() {
            let of_config = |tag: &str| self.from_file("", "Configuration", tag).unwrap_or_default();
            if let Some(k) = Kind::ALL.into_iter().find(|k| k.plural() == low || k.folder().to_lowercase() == low) { return Ok(Some(Self::meta_list(self.cfg.objects.iter().filter(|o| o.kind == k).map(|o| format!("{}.{}", k.ru(), o.name))))) }
            if let Some(o) = OTHERS.iter().find(|o| o.3 == low || o.0.to_lowercase() == low) { return Ok(Some(Self::meta_list(names(&self.cfg.root.join(o.0)).into_iter().map(|n| format!("{}.{n}", o.1))))) }
            return Ok(Some(match low {
                "имя" | "name" => Value::str(&of_config("Name")), "синоним" | "synonym" => Value::str(&of_config("Synonym")), "версия" | "version" => Value::str(&of_config("Version")), "поставщик" | "vendor" => Value::str(&of_config("Vendor")),
                "основнойязык" | "defaultlanguage" => { let l = of_config("DefaultLanguage"); value(&format!("Язык.{}", l.rsplit('.').next().unwrap_or(""))) }
                _ => return Ok(None),
            }))
        }
        let p: Vec<&str> = path.split('.').collect();
        let name = p.last().copied().unwrap_or("");
        let Some(m) = self.meta_of(&p) else {
            let Some(o) = OTHERS.iter().find(|o| o.1 == p[0]) else { return Ok(None) };
            return Ok(match low {
                "имя" | "name" => Some(Value::str(name)), "синоним" | "synonym" => Some(Value::str(&self.from_file(o.0, name, "Synonym").unwrap_or_default())), "комментарий" | "comment" => Some(Value::str(&self.from_file(o.0, name, "Comment").unwrap_or_default())),
                "кодязыка" | "languagecode" if o.0 == "Languages" => Some(Value::str(&self.from_file(o.0, name, "LanguageCode").unwrap_or_default())),
                _ if o.0 == "ScheduledJobs" => self.job_meta_get(name, low),
                _ => None,
            });
        };
        let o = self.meta(m);
        let part = self.part(m, &p);
        Ok(Some(match (low, &part) {
            ("имя" | "name", _) => Value::str(name),
            ("синоним" | "synonym", _) => Value::str(match &part { Part::Whole => &o.synonym, Part::Field(f) => &f.title, Part::Table(t) => &t.title, Part::Value(s) => s, Part::Other => name }),
            ("комментарий" | "comment", _) => Value::str(""),
            ("тип" | "type", Part::Field(f)) => Value::obj(Obj::Types(f.ty.clone())),
            ("тип" | "type", Part::Whole) if o.kind == Kind::Constant => Value::obj(Obj::Types(o.fields[0].ty.clone())),
            ("тип" | "type", Part::Whole) if o.kind == Kind::Chart => Value::obj(Obj::Types(o.value_type.clone())),
            ("проверказаполнения" | "fillchecking", Part::Field(f)) => Value::Sys("ПроверкаЗаполнения".into(), if f.required { "ВыдаватьОшибку" } else { "НеПроверять" }.into()),
            ("длинакода" | "codelength" | "длинаномера" | "numberlength", Part::Whole) => Value::int(o.code_len as i64),
            ("автонумерация" | "autonumbering", Part::Whole) => Value::Bool(o.autonumber),
            ("реквизиты" | "attributes", Part::Table(t)) => Self::meta_list(t.fields.iter().filter(|f| f.role != Role::Std).map(|f| format!("{path}.Реквизит.{}", f.name))),
            (_, Part::Whole) => return Ok(self.parts(m, low)),
            _ => return Ok(None),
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
                Some(Value::Type(t)) => { let t = t.split_once('.').unwrap_or((t, "")); (0..self.cfg.objects.len()).find(|i| { let o = self.meta(*i); o.low == t.1 && t.0.starts_with(&o.kind.ru().to_lowercase()) }).map_or(Value::Undefined, |i| self.meta_value(i)) }
                _ => return Err("Нужен тип".into()),
            },
            "содержит" | "contains" if path.is_empty() => Value::Bool(matches!(a.first(), Some(Value::Sys(k, _)) if &**k == META)),
            _ => return Ok(None),
        }))
    }
    /// The name as this module writes it: names of kinds and parts in Russian, the rest as in the configuration.
    fn full_name(&self, t: &str) -> Option<String> {
        let p: Vec<String> = t.split('.').map(|s| s.trim().to_lowercase()).collect();
        let k = Kind::ALL.into_iter().find(|k| k.ru().to_lowercase() == p[0] || k.tag().to_lowercase() == p[0]);
        let mut at = match k {
            Some(k) => { let o = self.meta(self.cfg.find(k, p.get(1)?)?); format!("{}.{}", k.ru(), o.name) }
            None => { let n = p.get(1)?; let o = OTHERS.iter().find(|o| o.1.to_lowercase() == p[0] || o.2.to_lowercase() == p[0])?; format!("{}.{}", o.1, names(&self.cfg.root.join(o.0)).into_iter().find(|x| x.to_lowercase() == *n)?) }
        };
        for x in p[2..].chunks(2) {
            let list = match &*x[0] { "табличнаячасть" | "tabularsection" => "табличныечасти", "перерасчет" | "recalculation" => "перерасчеты", w => PARTS.iter().find(|p| p.0.to_lowercase() == w || p.1.to_lowercase() == w)?.2 };
            let Value::Obj(l) = self.meta_get(&at, list).ok()?? else { return None };
            let Obj::MetaList(l) = &*l else { return None };
            at = l.iter().find(|n| n.rsplit('.').next().map(str::to_lowercase).as_ref() == x.get(1))?.clone();
        }
        Some(at)
    }
    pub(crate) fn meta_list_call(&self, l: &[String], low: &str, a: &[Value]) -> Res<Option<Value>> {
        Ok(Some(match low {
            "количество" | "count" => Value::int(l.len() as i64),
            "найти" | "find" => { let n = self.text(a.first().ok_or("Недостаточно фактических параметров")?)?.to_lowercase(); in_list(l, &n).unwrap_or(Value::Undefined) }
            "получить" | "get" => l.get(crate::interp::idx(a.first().ok_or("Недостаточно фактических параметров")?)?).map(|p| value(p)).ok_or("Индекс за границами")?,
            "содержит" | "contains" => Value::Bool(matches!(a.first(), Some(Value::Sys(k, p)) if &**k == META && l.iter().any(|x| **x == **p))),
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
        let low = n.to_lowercase();
        out += &format!(".{w}.{}", if w == "StandardAttribute" { crate::meta::std_en(&low).unwrap_or(&low) } else { &low });
    }
    Some(out.to_lowercase())
}
/// An element of a collection by its name in lower case.
pub(crate) fn in_list(l: &[String], low: &str) -> Option<Value> { l.iter().find(|p| p.rsplit('.').next().is_some_and(|n| n.to_lowercase() == low)).map(|p| value(p)) }
/// Names of types a module may write in English.
pub fn type_name(t: &str) -> String {
    let low = t.trim().to_lowercase();
    if let Some((k, n)) = low.split_once('.') {
        for (en, ru) in [("recordsetmanager", "менеджерзаписи"), ("recordmanager", "менеджерзаписи"), ("recordset", "наборзаписей"), ("recordkey", "ключзаписи"), ("valuemanager", "менеджерзначения"), ("tabularsection", "табличнаячасть"), ("manager", "менеджер"), ("object", "объект"), ("ref", "ссылка")] {
            if let Some(k) = k.strip_suffix(en).and_then(|k| Kind::ALL.into_iter().find(|x| x.tag().to_lowercase() == k)) { return format!("{}{ru}.{n}", k.ru().to_lowercase()) }
        }
        return low;
    }
    const SIMPLE: [(&str, &str); 26] = [("string", "строка"), ("number", "число"), ("date", "дата"), ("boolean", "булево"), ("undefined", "неопределено"), ("type", "тип"), ("array", "массив"), ("structure", "структура"), ("map", "соответствие"), ("keyandvalue", "ключизначение"), ("valuetable", "таблицазначений"), ("valuetablerow", "строкатаблицызначений"),
        ("valuetree", "деревозначений"), ("valuetreerow", "строкадеревазначений"), ("valuelist", "списокзначений"), ("typedescription", "описаниетипов"), ("spreadsheetdocument", "табличныйдокумент"), ("textdocument", "текстовыйдокумент"), ("query", "запрос"), ("queryresult", "результатзапроса"), ("color", "цвет"), ("font", "шрифт"), ("picture", "картинка"), ("pointintime", "моментвремени"), ("boundary", "граница"), ("datacompositionfield", "полекомпоновкиданных")];
    SIMPLE.iter().find(|x| x.0 == low).map_or(low, |x| x.1.into())
}
