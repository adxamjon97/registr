//! `ПолучитьИсполняемуюСхемуКомпоновкиДанных()` and `ПолучитьИсполняемыеНастройкиКомпоновкиДанных()` of a table that shows a dynamic list: a module composes the same rows by itself.
use crate::dcs::{Part, part_of, sys};
use crate::form::List;
use crate::interp::{Interp, Res};
use crate::value::Value;

const SET: &str = "НаборДанныхДинамическогоСписка";

impl Interp {
    /// The schema with the query of the list, its fields and parameters.
    pub(crate) fn list_running_schema(&self, l: &List) -> Value {
        let schema = self.list_schema(l);
        let text = match l.table.get() {
            Some(m) if l.text.borrow().trim().is_empty() => { let m = self.meta(m); format!("ВЫБРАТЬ * ИЗ {}.{} КАК Т", m.kind.ru(), m.name) }
            _ => l.text.borrow().clone(),
        };
        if let Some(set) = inside(&schema, "наборыданных").first().and_then(part_of) { set.put("имя", Value::str(SET)); set.put("запрос", Value::str(&text)) }
        schema
    }
    /// The filter, the order, the appearance and the parameters that work now, with the columns the table shows.
    pub(crate) fn list_running_settings(&self, l: &List, columns: &[String]) -> Res {
        let composer = self.list_composer_of(l);
        let settings = part_of(&composer).map(crate::dcs::effective).ok_or("У списка нет настроек")?;
        // a form names standard attributes in English, the query of the list as it was written
        let schema = self.list_running_schema(l);
        let text = part_of(&schema).map(|p| p.inside("наборыданных")).and_then(|s| s.first().and_then(part_of).map(|p| p.str("запрос"))).unwrap_or_default();
        let have = crate::query::columns(&text).ok().flatten().unwrap_or_default();
        let own = |n: &String| {
            let (first, rest) = n.split_once('.').map_or((n.as_str(), ""), |(a, b)| (a, b));
            let low = first.to_lowercase();
            let Some(ru) = have.iter().all(|h| h.to_lowercase() != low).then(|| crate::meta::std_ru(&low)).flatten() else { return n.clone() };
            let named = l.table.get().and_then(|m| self.meta(m).fields.iter().find(|f| f.low == ru).map(|f| f.name.clone())).unwrap_or_else(|| ru.into());
            if rest.is_empty() { named } else { format!("{named}.{rest}") }
        };
        if inside(&settings, "выбор").is_empty() {
            for n in columns { let f = Part::new("ВыбранноеПолеКомпоновкиДанных"); if let Some(p) = part_of(&f) { p.put("поле", sys("ПолеКомпоновкиДанных", &own(n))) } under(&settings, "выбор", f) }
        }
        if inside(&settings, "структура").is_empty() {
            let details = Part::new("ГруппировкаКомпоновкиДанных");
            under(&details, "выбор", Part::new("АвтоВыбранноеПолеКомпоновкиДанных"));
            under(&details, "порядок", Part::new("АвтоЭлементПорядкаКомпоновкиДанных"));
            under(&settings, "структура", details);
        }
        // fields that may be chosen are those of the query of the list
        at_home(&settings, &schema);
        Ok(settings)
    }
}
fn at_home(v: &Value, schema: &Value) {
    let Some(p) = part_of(v) else { return };
    if matches!(&*p.home.borrow(), Value::Undefined) { *p.home.borrow_mut() = schema.clone() }
    for x in p.props.borrow().iter() { at_home(&x.value, schema) }
    for x in p.items.borrow().iter() { at_home(x, schema) }
}
fn inside(v: &Value, low: &str) -> Vec<Value> { part_of(v).map(|p| p.at(low)).as_ref().and_then(part_of).map(|l| l.items.borrow().clone()).unwrap_or_default() }
fn under(v: &Value, low: &str, x: Value) { if let Some(l) = part_of(v).map(|p| p.at(low)) { if let Some(l) = part_of(&l) { l.items.borrow_mut().push(x) } } }
