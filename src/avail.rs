//! What a schema lets the settings use: `ДоступныеПоляОтбора`, `ДоступныеПоляВыбора`, `ДоступныеПоляПорядка`, `ДоступныеПоляГруппировок`, `ДоступныеПараметры`.
//! A type that the schema does not name is found when it is asked for, by the query of the data set.
use crate::dcs::{part_of, sys, Part};
use crate::dcs_run::path_of;
use crate::interp::Interp;
use crate::meta::Ty;
use crate::objects::Obj;
use crate::value::Value;

#[derive(Clone, Copy, PartialEq)]
enum Use { Filter, Choice, Order, Group }
struct Known { path: String, title: String, ty: Value, sum: bool }

/// The settings, with everything in them, know their schema.
pub(crate) fn settle(v: &Value, schema: &Value) {
    let Some(p) = part_of(v) else { return };
    *p.home.borrow_mut() = schema.clone();
    for n in p.props.borrow().iter() { settle(&n.value, schema) }
    for i in p.items.borrow().iter() { settle(i, schema) }
}
fn typed(v: &Value) -> bool { matches!(v, Value::Obj(o) if matches!(&**o, Obj::Types(t) if !t.any)) }
fn title(p: &Part, path: &str) -> String { let t = p.str("заголовок"); if t.is_empty() { crate::ui::label(path.rsplit('.').next().unwrap_or(path)) } else { t } }
/// Fields of the schema, by its order.
fn known(s: &Part) -> Vec<Known> {
    let sums: std::collections::HashSet<String> = s.inside("поляитога").iter().filter_map(part_of).map(|t| crate::fast::low(&t.str("путькданным"))).collect();
    let mut seen = std::collections::HashSet::new();
    let mut r: Vec<Known> = vec![];
    let mut add = |p: &Part| {
        let path = { let x = p.str("путькданным"); if x.is_empty() { p.str("поле") } else { x } };
        let low = crate::fast::low(&path);
        if path.is_empty() || seen.contains(&low) { return }
        let sum = sums.contains(&low);
        seen.insert(low);
        r.push(Known { sum, title: title(p, &path), ty: p.at("типзначения"), path });
    };
    fn sets(s: &[Value], add: &mut dyn FnMut(&Part)) { for d in s.iter().filter_map(part_of) { for f in d.inside("поля").iter().filter_map(part_of) { add(f) } sets(&d.inside("элементы"), add) } }
    sets(&s.inside("наборыданных"), &mut add);
    for f in s.inside("вычисляемыеполя").iter().filter_map(part_of) { add(f) }
    r
}
fn collection(kind: &str, schema: &Value, items: Vec<Value>) -> Value { let v = Part::new(kind); if let Some(p) = part_of(&v) { *p.home.borrow_mut() = schema.clone(); *p.items.borrow_mut() = items } v }
fn one(u: Use, schema: &Value, f: &Known, folder: bool, up: &Value) -> Value {
    let v = Part::new(if u == Use::Filter { "ДоступноеПолеОтбораКомпоновкиДанных" } else { "ДоступноеПолеКомпоновкиДанных" });
    if let Some(p) = part_of(&v) {
        *p.home.borrow_mut() = schema.clone();
        p.put("поле", sys("ПолеКомпоновкиДанных", &f.path)); p.put("заголовок", Value::str(&f.title)); p.put("ресурс", Value::Bool(f.sum)); p.put("папка", Value::Bool(folder)); p.put("родитель", up.clone());
        if typed(&f.ty) { p.put("типзначения", f.ty.clone()) }
    }
    v
}
fn types(t: Ty) -> Value { Value::obj(Obj::Types(t)) }
/// `НайтиПараметры` of a query: each once, in the order of the text. What type the query expects is not worked out, so `ТипЗначения` allows any.
pub(crate) fn params_of(text: &str) -> crate::interp::Res {
    use crate::lexer::Tok;
    let t = crate::lexer::lex(text, true)?;
    let mut names: Vec<String> = vec![];
    for w in t.windows(2) { if let (Tok::P("&"), Tok::Ident(n)) = (&w[0].tok, &w[1].tok) { let n = n.name.to_string(); if !names.iter().any(|x| x.to_lowercase() == n.to_lowercase()) { names.push(n) } } }
    Ok(collection("ОписаниеПараметровЗапроса", &Value::Undefined, names.into_iter().map(|n| { let v = Part::new("ОписаниеПараметраЗапроса"); if let Some(p) = part_of(&v) { p.put("имя", Value::str(&n)); p.put("типзначения", types(Ty { any: true, ..Default::default() })) } v }).collect()))
}
impl Interp {
    fn schema_of(&self, v: &Value) -> Value {
        // `ИсточникДоступныхНастроек` may hold an address
        if let Value::Str(_) = v { return self.builtin("получитьизвременногохранилища", &mut [v.clone()]).and_then(|r| r.ok()).unwrap_or(Value::Undefined) }
        v.clone()
    }
    /// `None`: not a property of this kind.
    pub(crate) fn avail_get(&self, p: &Part, low: &str) -> Option<Value> {
        let schema = self.schema_of(&p.home.borrow().clone());
        let (whole, list) = (p.kind == "НастройкиКомпоновкиДанных", p.kind);
        let u = match low {
            "доступныеполяотбора" | "filteravailablefields" if whole || list == "ОтборКомпоновкиДанных" || list == "ГруппаЭлементовОтбораКомпоновкиДанных" => Use::Filter,
            "доступныеполявыбора" | "selectionavailablefields" if whole || list == "ВыбранныеПоляКомпоновкиДанных" || list == "ГруппаВыбранныхПолейКомпоновкиДанных" => Use::Choice,
            "доступныеполяпорядка" | "orderavailablefields" if whole || list == "ПорядокКомпоновкиДанных" => Use::Order,
            "доступныеполягруппировок" | "groupavailablefields" if whole => Use::Group,
            "доступныеполяполейгруппировок" | "groupfieldsavailablefields" if whole || list == "ПоляГруппировкиКомпоновкиДанных" => Use::Group,
            "доступныеполяполей" | "fieldsavailablefields" if list == "ОформляемыеПоляКомпоновкиДанных" => Use::Choice,
            "доступныепараметры" | "availableparameters" if list == "ЗначенияПараметровДанныхКомпоновкиДанных" => return Some(self.avail_params(&schema)),
            "типзначения" | "valuetype" if list.starts_with("ДоступноеПоле") => {
                let v = p.at("типзначения");
                if matches!(v, Value::Undefined) && !p.on("папка") { if let Some(t) = path_of(&p.at("поле")).and_then(|f| self.field_type(&schema, &Part::new("НастройкиКомпоновкиДанных"), &f)) { p.put("типзначения", types(t)) } }
                return Some(p.at("типзначения"));
            }
            "элементы" | "items" if list.starts_with("ДоступноеПоле") => {
                if p.items.borrow().is_empty() { let v = self.under(p, &schema); *p.items.borrow_mut() = v }
                return Some(collection("ДоступныеПоляКомпоновкиДанных", &schema, p.list()));
            }
            "доступныевидысравнения" | "availablecomparetypes" if list == "ДоступноеПолеОтбораКомпоновкиДанных" => return self.comparisons(p),
            _ => return None,
        };
        let Some(s) = part_of(&schema) else { return Some(collection("ДоступныеПоляКомпоновкиДанных", &schema, vec![])) };
        let mut items: Vec<Value> = known(s).iter().filter(|f| u != Use::Group || !f.sum).map(|f| one(u, &schema, f, false, &Value::Undefined)).collect();
        if matches!(u, Use::Filter | Use::Choice) {
            let of: Vec<(String, String, Value)> = s.inside("параметры").iter().filter_map(part_of).map(|x| (x.str("имя"), title(x, &x.str("имя")), x.at("типзначения"))).collect();
            if !of.is_empty() {
                let up = one(u, &schema, &Known { path: "ПараметрыДанных".into(), title: "Параметры".into(), ty: Value::Undefined, sum: false }, true, &Value::Undefined);
                let inner = of.into_iter().map(|(n, t, ty)| one(u, &schema, &Known { path: format!("ПараметрыДанных.{n}"), title: t, ty, sum: false }, false, &Value::Undefined)).collect();
                if let Some(p) = part_of(&up) { *p.items.borrow_mut() = inner }
                items.push(up);
            }
        }
        Some(collection("ДоступныеПоляКомпоновкиДанных", &schema, items))
    }
    /// Fields of the objects a field refers to.
    fn under(&self, p: &Part, schema: &Value) -> Vec<Value> {
        let (Some(path), Some(Value::Obj(t))) = (path_of(&p.at("поле")), self.avail_get(p, "типзначения")) else { return vec![] };
        let Obj::Types(t) = &*t else { return vec![] };
        let u = if p.kind == "ДоступноеПолеОтбораКомпоновкиДанных" { Use::Filter } else { Use::Choice };
        let mut r: Vec<Known> = vec![];
        for m in &t.refs { for f in &self.cfg.objects[*m].fields { if f.low != "ссылка" && !r.iter().any(|x| x.title == f.name) { r.push(Known { path: format!("{path}.{}", f.name), title: f.name.clone(), ty: types(f.ty.clone()), sum: false }) } } }
        r.iter_mut().for_each(|k| k.title = crate::ui::label(&k.title));
        r.iter().map(|f| one(u, schema, f, false, &Value::Undefined)).collect()
    }
    fn comparisons(&self, p: &Part) -> Option<Value> {
        let l = self.create("списокзначений", &[]).ok()?;
        let Some(Value::Obj(t)) = self.avail_get(p, "типзначения") else { return Some(l) };
        let Obj::Types(t) = &*t else { return Some(l) };
        let mut names = vec!["Равно", "НеРавно"];
        if t.num.is_some() || t.date || t.str.is_some() { names.extend(["Больше", "БольшеИлиРавно", "Меньше", "МеньшеИлиРавно"]) }
        if !t.boolean || t.mixed() { names.extend(["ВСписке", "НеВСписке"]) }
        if t.str.is_some() { names.extend(["Содержит", "НеСодержит", "НачинаетсяС", "НеНачинаетсяС", "Подобно", "НеПодобно"]) }
        if t.refs.iter().any(|m| self.cfg.objects[*m].field("родитель").is_some()) { names.extend(["ВИерархии", "НеВИерархии", "ВСпискеПоИерархии", "НеВСпискеПоИерархии"]) }
        names.extend(["Заполнено", "НеЗаполнено"]);
        for n in names { self.call_method(&l, "Добавить", vec![sys("ВидСравненияКомпоновкиДанных", n)]).ok()?; }
        Some(l)
    }
    fn avail_params(&self, schema: &Value) -> Value {
        let items = part_of(schema).map(|s| s.inside("параметры")).unwrap_or_default().iter().filter_map(part_of).map(|x| {
            let v = Part::new("ДоступныйПараметрКомпоновкиДанных");
            if let Some(p) = part_of(&v) {
                let n = x.str("имя");
                p.put("параметр", sys("ПараметрКомпоновкиДанных", &n)); p.put("заголовок", Value::str(&title(x, &n)));
                for k in ["значение", "типзначения", "доступенсписокзначений", "доступныезначения", "запрещатьнезаполненныезначения", "использование"] { let y = x.at(k); if !matches!(y, Value::Undefined) { p.put(k, y) } }
            }
            v
        }).collect();
        collection("ДоступныеПараметрыКомпоновкиДанных", schema, items)
    }
    /// `НайтиПоле`, `НайтиПараметр`: by a field or its text, whatever the case of letters.
    pub(crate) fn avail_call(&self, p: &Part, low: &str, a: &[Value]) -> crate::interp::Res<Option<Value>> {
        let want = |v: &Value| match v { Value::Sys(k, t) if &**k == "ПолеКомпоновкиДанных" || &**k == "ПараметрКомпоновкиДанных" => Ok(t.to_lowercase()), v => self.text(v).map(|t| t.to_lowercase()) };
        let first = || a.first().ok_or("Недостаточно фактических параметров");
        Ok(Some(match (p.kind, low) {
            ("ДоступныеПараметрыКомпоновкиДанных", "найтипараметр" | "findparameter" | "найти" | "find") => { let n = want(first()?)?; p.param(&n).unwrap_or(Value::Undefined) }
            ("ДоступныеПоляКомпоновкиДанных", "найтиполе" | "findfield") => { let n = want(first()?)?; self.find_field(&p.list(), &n).unwrap_or(Value::Undefined) }
            (k, "количество" | "count") if k.starts_with("Доступные") || k == "ОписаниеПараметровЗапроса" => Value::int(p.list().len() as i64),
            (k, "получить" | "get") if k.starts_with("Доступные") || k == "ОписаниеПараметровЗапроса" => { let n: usize = self.text(first()?)?.parse().map_err(|_| "Индекс находится за границами массива")?; p.list().get(n).cloned().ok_or("Индекс находится за границами массива")? }
            ("ОписаниеПараметровЗапроса", "найти" | "find") => { let n = want(first()?)?; p.list().into_iter().find(|x| part_of(x).is_some_and(|x| x.str("имя").to_lowercase() == n)).unwrap_or(Value::Undefined) }
            _ => return Ok(None),
        }))
    }
    fn find_field(&self, items: &[Value], want: &str) -> Option<Value> {
        for v in items {
            let Some(p) = part_of(v) else { continue };
            let Some(path) = path_of(&p.at("поле")).map(|p| p.to_lowercase()) else { continue };
            if path == want { return Some(v.clone()) }
            if want.strip_prefix(&*path).is_some_and(|r| r.starts_with('.')) {
                // a field of the schema may have the dotted name itself
                if let Some(x) = items.iter().find(|x| part_of(x).and_then(|x| path_of(&x.at("поле"))).is_some_and(|f| f.to_lowercase() == want)) { return Some(x.clone()) }
                if let Some(x) = part_of(&self.avail_get(p, "элементы")?).and_then(|c| self.find_field(&c.list(), want)) { return Some(x) }
            }
        }
        None
    }
}
