//! Storages of settings of the platform: `ХранилищеОбщихНастроек` and the others, all in one table of the base.
//! A setting is found by its storage, its user, the key of an object and a key of its own. In a base without users all of it has one owner.
use crate::db::{Db, Sql};
use crate::form::{form, Holds};
use crate::interp::{struct_put, Exc, Interp, Res};
use crate::meta::Ty;
use crate::objects::*;
use crate::rights::DENIED;
use crate::value::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

const TABLE: &str = "_Настройки";
/// Names in both languages and the mark in the table.
const STORES: [(&str, &str, &str); 6] = [
    ("ХранилищеОбщихНастроек", "CommonSettingsStorage", "Общие"), ("ХранилищеСистемныхНастроек", "SystemSettingsStorage", "Системные"), ("ХранилищеНастроекДанныхФорм", "FormDataSettingsStorage", "ДанныеФорм"),
    ("ХранилищеВариантовОтчетов", "ReportsVariantsStorage", "ВариантыОтчетов"), ("ХранилищеПользовательскихНастроекОтчетов", "ReportsUserSettingsStorage", "НастройкиОтчетов"),
    ("ХранилищеПользовательскихНастроекДинамическихСписков", "DynamicListsUserSettingsStorage", "НастройкиСписков"),
];
/// Properties of `ОписаниеНастроек`, columns of `ВыборкаНастроек`.
const PARTS: [(&str, &str); 6] = [("КлючОбъекта", "objectkey"), ("КлючНастроек", "settingskey"), ("Представление", "presentation"), ("Пользователь", "user"), ("ДополнительныеСвойства", "additionalproperties"), ("Настройки", "settings")];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Store { Common, System, FormData, Variants, Reports, Lists }
const ALL: [Store; 6] = [Store::Common, Store::System, Store::FormData, Store::Variants, Store::Reports, Store::Lists];
impl Store {
    pub(crate) fn by_name(low: &str) -> Option<Store> { STORES.iter().position(|s| crate::fast::is(s.0, low) || crate::fast::is(s.1, low)).map(|k| ALL[k]) }
    fn mark(self) -> Sql { Sql::Text(STORES[self as usize].2.into()) }
}
/// One setting as the table has it. `more`: `ДополнительныеСвойства`, `value`: see `storage.rs`.
struct Row { who: String, object: String, key: String, title: String, more: Vec<u8>, value: Vec<u8> }

/// The table, for bases that were made before it, too.
pub(crate) fn table(c: &Db) -> String {
    let (text, blob) = if c.is_pg() { ("text COLLATE \"C\"", "bytea") } else { ("TEXT", "BLOB") };
    format!("CREATE TABLE IF NOT EXISTS \"{TABLE}\"(\"Вид\" {text}, \"Кто\" {text}, \"Объект\" {text}, \"Ключ\" {text}, \"Представление\" {text}, \"Свойства\" {blob}, \"Значение\" {blob}, PRIMARY KEY(\"Вид\", \"Кто\", \"Объект\", \"Ключ\"));")
}
/// What the program itself keeps about the base as a text, for those who have no interpreter.
pub(crate) fn note(c: &Db, what: &str) -> Result<Option<String>, String> {
    Ok(c.rows(&format!("SELECT \"Значение\" FROM \"{TABLE}\" WHERE \"Вид\" = 'Служба' AND \"Объект\" = ?1"), &[Sql::Text(what.into())])?.pop().and_then(|mut r| if let Some(Sql::Blob(b)) = r.pop() { String::from_utf8(b).ok() } else { None }))
}
pub(crate) fn put_note(c: &Db, what: &str, text: &str) -> Result<(), String> {
    c.run(&format!("INSERT INTO \"{TABLE}\"(\"Вид\", \"Кто\", \"Объект\", \"Ключ\", \"Представление\", \"Свойства\", \"Значение\") VALUES('Служба', '', ?1, '', '', ?2, ?3) ON CONFLICT(\"Вид\", \"Кто\", \"Объект\", \"Ключ\") DO UPDATE SET \"Значение\" = excluded.\"Значение\""), &[Sql::Text(what.into()), Sql::Blob(vec![]), Sql::Blob(text.as_bytes().to_vec())]).map(|_| ())
}
pub(crate) fn drop_note(c: &Db, what: &str) -> Result<(), String> { c.run(&format!("DELETE FROM \"{TABLE}\" WHERE \"Вид\" = 'Служба' AND \"Объект\" = ?1"), &[Sql::Text(what.into())]).map(|_| ()) }
/// A user who is gone leaves nothing behind.
pub(crate) fn forget(c: &Db, id: &[u8; 16]) -> Result<(), String> { crate::usage::forget(c, &crate::value::hex(id))?; c.run(&format!("DELETE FROM \"{TABLE}\" WHERE \"Кто\" = ?1"), &[Sql::Text(crate::value::hex(id))]).map(|_| ()) }
/// The owner of settings kept for a name before there is such a user; `meet` gives them to him when he is written.
fn waiting(low: &str) -> String { format!("имя:{low}") }
pub(crate) fn meet(c: &Db, name: &str, id: &[u8; 16]) -> Result<(), String> {
    let (from, to) = (Sql::Text(waiting(&name.trim().to_lowercase())), Sql::Text(crate::value::hex(id)));
    if c.rows(&format!("SELECT 1 FROM \"{TABLE}\" WHERE \"Кто\" = ?1 LIMIT 1"), std::slice::from_ref(&from))?.is_empty() { return Ok(()) }
    c.run(&format!("DELETE FROM \"{TABLE}\" WHERE \"Кто\" = ?2 AND EXISTS(SELECT 1 FROM \"{TABLE}\" n WHERE n.\"Кто\" = ?1 AND n.\"Вид\" = \"{TABLE}\".\"Вид\" AND n.\"Объект\" = \"{TABLE}\".\"Объект\" AND n.\"Ключ\" = \"{TABLE}\".\"Ключ\")"), &[from.clone(), to.clone()])?;
    c.run(&format!("UPDATE \"{TABLE}\" SET \"Кто\" = ?2 WHERE \"Кто\" = ?1"), &[from, to]).map(|_| ())
}
pub(crate) fn part_ru(low: &str) -> String { PARTS.iter().find(|p| p.1 == low).map_or_else(|| low.into(), |p| p.0.to_lowercase()) }
/// `Новый ОписаниеНастроек`
pub(crate) fn description() -> Obj {
    let s = RefCell::new(vec![]);
    for (n, _) in &PARTS[..5] { let _ = struct_put(&s, n, if *n == PARTS[4].0 { Value::obj(Obj::Struct(Default::default())) } else { Value::str("") }); }
    Obj::Described(Rc::new(Obj::Struct(s)))
}

impl Interp {
    /// The owner of what is kept now, empty in a base without users.
    pub(crate) fn owner(&self) -> String { self.access.user.borrow().as_ref().map(|u| crate::value::hex(&u.id)).unwrap_or_default() }
    /// The owner by the name a module gives; settings of others are for an administrator.
    fn owner_named(&self, name: Option<&Value>) -> Res<String> {
        let n = match name { None | Some(Value::Undefined) => return Ok(self.owner()), Some(v) => self.text(v)? };
        let low = n.trim().to_lowercase();
        if low == self.user_name().trim().to_lowercase() { return Ok(self.owner()) }
        self.admin()?;
        if low.is_empty() { return Ok(String::new()) }
        Ok(self.users()?.into_iter().find(|u| u.name.trim().to_lowercase() == low).map_or_else(|| waiting(&low), |u| crate::value::hex(&u.id)))
    }
    /// `None` for a part: any.
    fn kept(&self, s: Store, who: Option<&str>, object: Option<&str>, key: Option<&str>) -> Res<Vec<Row>> {
        let (w, p) = narrowed(s, who, object, key);
        let text = |v: &Sql| if let Sql::Text(s) = v { s.clone() } else { String::new() };
        let bytes = |v: &Sql| if let Sql::Blob(b) = v { b.clone() } else { vec![] };
        Ok(self.db.rows(&format!("SELECT \"Кто\", \"Объект\", \"Ключ\", \"Представление\", \"Свойства\", \"Значение\" FROM \"{TABLE}\" WHERE {w} ORDER BY \"Кто\", \"Объект\", \"Ключ\""), &p)?.iter()
            .map(|r| Row { who: text(&r[0]), object: text(&r[1]), key: text(&r[2]), title: text(&r[3]), more: bytes(&r[4]), value: bytes(&r[5]) }).collect())
    }
    fn put_setting(&self, s: Store, r: Row) -> Res<()> {
        self.db.run(&format!("INSERT INTO \"{TABLE}\"(\"Вид\", \"Кто\", \"Объект\", \"Ключ\", \"Представление\", \"Свойства\", \"Значение\") VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT(\"Вид\", \"Кто\", \"Объект\", \"Ключ\") DO UPDATE SET \"Представление\" = excluded.\"Представление\", \"Свойства\" = excluded.\"Свойства\", \"Значение\" = excluded.\"Значение\""),
            &[s.mark(), Sql::Text(r.who), Sql::Text(r.object), Sql::Text(r.key), Sql::Text(r.title), Sql::Blob(r.more), Sql::Blob(r.value)])?;
        Ok(())
    }

    /// What modules have said about the base itself: a lock of sessions, rules of passwords.
    pub(crate) fn about(&self, what: &str) -> Res<Option<Value>> {
        self.db.rows(&format!("SELECT \"Значение\" FROM \"{TABLE}\" WHERE \"Вид\" = 'База' AND \"Объект\" = ?1"), &[Sql::Text(what.into())])?.first().map(|r| if let Sql::Blob(b) = &r[0] { self.store_value(b) } else { Ok(Value::Undefined) }).transpose()
    }
    pub(crate) fn say_about(&self, what: &str, v: &Value) -> Res<()> {
        self.db.run(&format!("DELETE FROM \"{TABLE}\" WHERE \"Вид\" = 'База' AND \"Объект\" = ?1"), &[Sql::Text(what.into())])?;
        if matches!(v, Value::Undefined) { return Ok(()) }
        self.db.run(&format!("INSERT INTO \"{TABLE}\"(\"Вид\", \"Кто\", \"Объект\", \"Ключ\", \"Представление\", \"Свойства\", \"Значение\") VALUES('База', '', ?1, '', '', ?2, ?3)"), &[Sql::Text(what.into()), Sql::Blob(vec![]), Sql::Blob(self.store_new(v, true)?)])?;
        Ok(())
    }

    // ---- for a window: settings of the user who works
    /// The key and the value of every setting of an object. What does not read any more is left out.
    pub fn settings(&self, s: Store, object: &str) -> Res<Vec<(String, Value)>> { Ok(self.kept(s, Some(&self.owner()), Some(object), None)?.into_iter().filter_map(|r| Some((r.key, self.store_value(&r.value).ok()?))).collect()) }
    /// `None` takes the setting away. A base that is busy is not waited for long: nobody has asked for this work.
    pub fn keep_settings(&self, all: &[(Store, &str, &str, Option<Value>)]) -> Res<()> {
        if all.is_empty() { return Ok(()) }
        self.db.wait(1000)?;
        let r = self.atomic(|| {
            for (s, object, key, v) in all { match v {
                Some(v) => self.put_setting(*s, Row { who: self.owner(), object: object.to_string(), key: key.to_string(), title: key.to_string(), more: vec![], value: self.store_new(v, false)? })?,
                None => self.drop_settings(*s, Some(&self.owner()), Some(object), Some(key))?,
            } }
            Ok(())
        });
        self.patience()?;
        r
    }
    fn drop_settings(&self, s: Store, who: Option<&str>, object: Option<&str>, key: Option<&str>) -> Res<()> { let (w, p) = narrowed(s, who, object, key); self.db.run(&format!("DELETE FROM \"{TABLE}\" WHERE {w}"), &p)?; Ok(()) }

    // ---- for modules
    fn describe(&self, d: Option<&Value>, r: &Row, user: &str) -> Res<()> {
        let Some(Value::Obj(o)) = d else { return Ok(()) };
        let Obj::Described(s) = &**o else { return Ok(()) };
        let Obj::Struct(s) = &**s else { return Ok(()) };
        for ((n, _), v) in PARTS.iter().zip([Value::str(&r.object), Value::str(&r.key), Value::str(&r.title), Value::str(user), self.more_of(r)?]) { struct_put(s, n, v)? }
        Ok(())
    }
    fn more_of(&self, r: &Row) -> Res { Ok(match self.store_value(&r.more)? { Value::Undefined => Value::obj(Obj::Struct(Default::default())), v => v }) }
    /// The presentation and the additional properties of a description.
    fn described(&self, d: Option<&Value>) -> Res<(String, Vec<u8>)> {
        match d {
            None | Some(Value::Undefined) => Ok(Default::default()),
            Some(v @ Value::Obj(o)) if matches!(&**o, Obj::Described(_)) => {
                let more = self.get(v, "дополнительныесвойства")?;
                let none = matches!(&more, Value::Obj(o) if matches!(&**o, Obj::Struct(s) if s.borrow().is_empty()));
                Ok((self.text(&self.get(v, "представление")?)?, if none { vec![] } else { self.store_new(&more, false)? }))
            }
            _ => Err("Нужно ОписаниеНастроек".into()),
        }
    }
    /// Methods of the storages. `None`: there is no such method.
    pub(crate) fn settings_call(&self, s: Store, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let arg = |i: usize| a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted"));
        // a key that is not given is the empty one
        let key = |i: usize| -> Res<String> { match arg(i) { None | Some(Value::Undefined) => Ok(String::new()), Some(v) => self.text(v) } };
        let may = || if self.can_named("saveuserdata", "configuration.") { Ok(()) } else { Err(Exc::from(format!("{DENIED} Сохранение данных пользователя"))) };
        let one = |who: &str| -> Res<Option<Row>> { Ok(self.kept(s, Some(who), Some(&key(0)?), Some(&key(1)?))?.pop()) };
        let name = |i: usize| -> Res<String> { match arg(i) { None | Some(Value::Undefined) => Ok(self.user_name()), Some(v) => self.text(v) } };
        Ok(Some(match low {
            "сохранить" | "save" => {
                let who = self.owner_named(arg(4))?;
                may()?;
                let v = arg(2).ok_or("Недостаточно фактических параметров")?;
                let (title, more) = self.described(arg(3))?;
                self.put_setting(s, Row { who, object: key(0)?, key: key(1)?, title, more, value: self.store_new(v, false)? })?;
                Value::Undefined
            }
            "загрузить" | "load" => match one(&self.owner_named(arg(3))?)? { Some(r) => { self.describe(arg(2), &r, &name(3)?)?; self.store_value(&r.value)? } None => Value::Undefined },
            // what is said to be undefined is any: `Удалить("Окно", Неопределено, Неопределено)` is for all keys of all users
            "удалить" | "delete" => {
                let any = |i: usize| matches!(arg(i), Some(Value::Undefined));
                let part = |i: usize| -> Res<Option<String>> { if any(i) { Ok(None) } else { key(i).map(Some) } };
                let who = if any(2) && !self.user_name().is_empty() { self.admin()?; None } else { Some(self.owner_named(arg(2))?) };
                self.drop_settings(s, who.as_deref(), part(0)?.as_deref(), part(1)?.as_deref())?;
                Value::Undefined
            }
            "получитьописание" | "getdescription" => match one(&self.owner_named(arg(2))?)? { Some(r) => { let d = Value::obj(description()); self.describe(Some(&d), &r, &name(2)?)?; d } None => Value::Undefined },
            "установитьописание" | "setdescription" | "сохранитьописание" | "savedescription" => {
                let who = self.owner_named(arg(3))?;
                may()?;
                let mut r = one(&who)?.ok_or("Настройка не найдена")?;
                (r.title, r.more) = self.described(arg(2))?;
                self.put_setting(s, r)?;
                Value::Undefined
            }
            "получитьсписок" | "getlist" => {
                let t = crate::form::choice_table();
                for r in self.kept(s, Some(&self.owner_named(arg(1))?), Some(&key(0)?), None)? { t.push(vec![Value::str(&r.key), Value::str(&r.title), Value::Bool(false), Value::Undefined]); }
                Value::obj(Obj::Choice(t))
            }
            "выбрать" | "select" => {
                let part = |k: usize| -> Res<Option<Value>> {
                    let Some(v @ Value::Obj(o)) = arg(0) else { return Ok(None) };
                    if !matches!(&**o, Obj::Struct(_)) { return Err("Отбор настроек: нужна структура".into()) }
                    Ok(self.get(v, &PARTS[k].0.to_lowercase()).or_else(|_| self.get(v, PARTS[k].1)).ok().filter(|v| !matches!(v, Value::Undefined)))
                };
                let text = |k: usize| -> Res<Option<String>> { part(k)?.map(|v| self.text(&v)).transpose() };
                // others are not seen by one who may not see them
                let who = match part(3)? { Some(n) => Some(self.owner_named(Some(&n))?), None if self.is_admin() => None, None => Some(self.owner()) };
                let names: HashMap<String, String> = if who.is_none() || self.is_admin() { self.users()?.into_iter().map(|u| (crate::value::hex(&u.id), u.name)).collect() } else { [(self.owner(), self.user_name())].into() };
                let title = text(2)?;
                let any = || Ty { any: true, ..Default::default() };
                let mut rows = vec![];
                for r in self.kept(s, who.as_deref(), text(0)?.as_deref(), text(1)?.as_deref())? {
                    if title.as_ref().is_some_and(|t| *t != r.title) { continue }
                    // a value about what the configuration has no more does not hide the others
                    let v = [Value::str(&r.object), Value::str(&r.key), Value::str(&r.title), Value::str(names.get(&r.who).map_or("", |n| n)), self.more_of(&r).unwrap_or(Value::Undefined), self.store_value(&r.value).unwrap_or(Value::Undefined)];
                    rows.push(v.iter().chain(&v).cloned().collect());
                }
                let list = (0..rows.len()).collect();
                Value::obj(Obj::Selection { rows: Rc::new(Rows { cols: PARTS.iter().map(|p| (p.0.to_string(), any())).chain(PARTS.iter().map(|p| (p.1.to_string(), any()))).collect(), rows, ..Default::default() }), list, at: Default::default() })
            }
            _ => return Ok(None),
        }))
    }

    // ---- what a form keeps by itself
    /// `АвтоматическоеСохранениеДанныхВНастройках`: attributes come back when the form is made.
    pub(crate) fn load_form(&self, o: &Rc<Obj>) -> Res<()> {
        let f = form(o);
        if f.def.saved.is_empty() { return Ok(()) }
        let Some((_, v)) = self.settings(Store::FormData, &f.def.name)?.into_iter().find(|s| s.0.is_empty()) else { return Ok(()) };
        let Value::Obj(m) = &v else { return Ok(()) };
        let Obj::Map(map) = &**m else { return Ok(()) };
        self.fire(o, 0, "beforeloaddatafromsettingsatserver", vec![v.clone()])?;
        for (k, a) in f.def.attrs.iter().enumerate().filter(|a| f.def.saved.contains(&a.1.low) && !a.1.main) {
            let Some(x) = map.borrow().items.iter().flatten().find(|x| x.0.text().to_lowercase() == a.low).map(|x| x.1.clone()) else { continue };
            // the attribute may have become another thing since then
            let same = |x: &Value, y: &Value| matches!((x, y), (Value::Obj(x), Value::Obj(y)) if x.type_name() == y.type_name());
            let old = f.values.borrow()[k].clone();
            if a.holds == Holds::Value && !matches!(old, Value::Obj(_)) { f.values.borrow_mut()[k] = crate::db::fit(&a.ty, &x) } else if same(&x, &old) { f.values.borrow_mut()[k] = x }
        }
        self.fire(o, 0, "onloaddatafromsettingsatserver", vec![v]).map(|_| ())
    }
    pub(crate) fn save_form(&self, o: &Rc<Obj>) -> Res<()> {
        let f = form(o);
        if f.def.saved.is_empty() || !self.can_named("saveuserdata", "configuration.") { return Ok(()) }
        let mut m = MapObj::default();
        for (a, v) in f.def.attrs.iter().zip(&*f.values.borrow()).filter(|a| f.def.saved.contains(&a.0.low) && !a.0.main) {
            // a table on the screen is not a reason to keep the form open
            if self.store_new(v, false).is_ok() { crate::interp::map_put(&mut m, Value::str(&a.name), v.clone()) }
        }
        let v = Value::obj(Obj::Map(RefCell::new(m)));
        self.fire(o, 0, "onsavedatainsettingsatserver", vec![v.clone()])?;
        self.keep_settings(&[(Store::FormData, &f.def.name, "", Some(v))])
    }
}
/// The condition of a query and its parameters.
fn narrowed(s: Store, who: Option<&str>, object: Option<&str>, key: Option<&str>) -> (String, Vec<Sql>) {
    let (mut w, mut p) = ("\"Вид\" = ?1".to_string(), vec![s.mark()]);
    for (c, v) in [("Кто", who), ("Объект", object), ("Ключ", key)] { if let Some(v) = v { p.push(Sql::Text(v.into())); w += &format!(" AND \"{c}\" = ?{}", p.len()) } }
    (w, p)
}
