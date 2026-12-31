//! Events of a manager about how things are called and which form they open: `ОбработкаПолученияПолейПредставления`, `ОбработкаПолученияПредставления`, `ОбработкаПолученияФормы`.
//!
//! The fields a text is made of are read for all things at once, so a page of a list costs one query and not one for each row.
use crate::form::Found;
use crate::interp::{struct_put, truth, Interp, Res};
use crate::meta::{place, std_en, MetaObj};
use crate::objects::Obj;
use crate::value::Value;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

type Id = [u8; 16];
/// Texts of references.
pub type Texts = HashMap<(usize, Id), String>;
const FIELDS: [&str; 2] = ["обработкаполученияполейпредставления", "presentationfieldsgetprocessing"];
const TEXT: [&str; 2] = ["обработкаполученияпредставления", "presentationgetprocessing"];
const FORM: [&str; 2] = ["обработкаполученияформы", "formgetprocessing"];

impl MetaObj {
    /// Whether the module of the manager may have the events of a text and of a form. The file is looked through once, so that others pay nothing.
    fn own(&self) -> (bool, bool) {
        *self.says.get_or_init(|| {
            let t = std::fs::read_to_string(self.dir.join("Ext/ManagerModule.bsl")).unwrap_or_default().to_lowercase();
            (TEXT.iter().any(|n| t.contains(n)), FORM.iter().any(|n| t.contains(n)))
        })
    }
    pub(crate) fn own_text(&self) -> bool { self.own().0 }
}
impl Interp {
    /// Runs an event of a manager; `None`: its module has none. `true`: the name is in English.
    fn manager_event(&self, m: usize, names: [&str; 2], a: &mut Vec<Value>) -> Res<Option<bool>> {
        let Some(module) = self.meta_module(m, true)? else { return Ok(None) };
        let Some((n, f)) = names.iter().enumerate().find_map(|(k, n)| Some((k, module.method(n)?))) else { return Ok(None) };
        let mut own = a[..a.len().min(f.params.len())].to_vec();
        self.call_module(module, &f.name.low, &mut own, None)?;
        a.splice(..own.len(), own);
        Ok(Some(n == 1))
    }
    /// The module says how things of this kind are called. While it does, a thing inside it has its usual text.
    pub(crate) fn has_own_text(&self, m: usize) -> bool { self.meta(m).own_text() && !self.telling.borrow().contains(&m) }
    /// The texts the module gives; those that are not there are left out.
    pub(crate) fn own_texts(&self, m: usize, ids: &[Id]) -> Res<Vec<(Id, String)>> {
        self.telling.borrow_mut().push(m);
        let r = self.tell(m, ids);
        self.telling.borrow_mut().pop();
        r
    }
    fn tell(&self, m: usize, ids: &[Id]) -> Res<Vec<(Id, String)>> {
        let o = self.meta(m);
        let list = Value::obj(Obj::Array(Default::default()));
        let mut a = vec![list, Value::Bool(true)];
        let english = self.manager_event(m, FIELDS, &mut a)?;
        let usual = Self::named_by(o);
        // the names as the module writes them, and the numbers of the fields
        let mut names: Vec<(String, usize)> = vec![];
        if english.is_some() && !truth(&a[1])? {
            let Value::Obj(l) = &a[0] else { return Err("ОбработкаПолученияПолейПредставления: нужен массив полей".into()) };
            let Obj::Array(l) = &**l else { return Err("ОбработкаПолученияПолейПредставления: нужен массив полей".into()) };
            for v in l.borrow().iter() {
                let n = v.text();
                names.push((n.clone(), place(&o.fields, &n.to_lowercase()).ok_or_else(|| format!("ОбработкаПолученияПолейПредставления: у «{}» нет поля «{n}»", o.name))?));
            }
        } else {
            for low in usual.iter().map(|f| f.low.as_str()).chain(["ссылка"]) {
                let Some(k) = place(&o.fields, low) else { continue };
                names.push((o.fields[k].name.clone(), k));
                if let Some(e) = std_en(low) { names.push((e.into(), k)) }
            }
        }
        let me = place(&o.fields, "ссылка").ok_or("Нет ссылки")?;
        let mut of: Vec<usize> = names.iter().map(|n| n.1).collect();
        of.sort_unstable();
        of.dedup();
        let mut out = vec![];
        let mut say = |id: Id, row: &[Value], standard: &dyn Fn() -> String| -> Res<()> {
            let s = RefCell::new(vec![]);
            for (n, k) in &names { struct_put(&s, n, of.iter().position(|x| x == k).map_or(Value::Undefined, |k| row[k].clone()))? }
            let mut a = vec![Value::obj(Obj::Struct(s)), Value::str(""), Value::Bool(true)];
            let own = self.manager_event(m, TEXT, &mut a)?.is_some() && !truth(&a[2])?;
            out.push((id, if own { self.text(&a[1])? } else { standard() }));
            Ok(())
        };
        if o.kind.listed() {
            for id in ids {
                let Some((k, v)) = o.values.iter().enumerate().find(|v| v.1.2 == *id) else { continue };
                let row: Vec<Value> = of.iter().map(|f| if *f == me { Value::Ref(m, *id) } else { Value::int(k as i64) }).collect();
                say(*id, &row, &|| if v.1.is_empty() { v.0.clone() } else { v.1.clone() })?;
            }
            return Ok(out)
        }
        let mut f: Vec<_> = of.iter().map(|k| o.fields[*k].clone()).collect();
        f.extend(usual);
        for (id, row) in self.rows_of(m, ids, f)? { say(id, &row, &|| Self::name_of(o, &row[of.len()..]))? }
        Ok(out)
    }
    /// The texts of all references among these values, asked for together. Empty ones are not among them.
    pub fn texts_of<'v>(&self, v: impl Iterator<Item = &'v Value>) -> Res<Texts> {
        let (mut of, mut seen, mut out): (HashMap<usize, Vec<Id>>, HashSet<(usize, Id)>, Texts) = Default::default();
        for v in v { if let Value::Ref(m, id) = v { if *id != [0; 16] && (!self.meta(*m).kind.listed() || self.has_own_text(*m)) && seen.insert((*m, *id)) { of.entry(*m).or_default().push(*id) } } }
        for (m, ids) in of {
            out.extend(self.texts(m, &ids)?.into_iter().map(|(id, t)| ((m, id), t)));
            for id in ids { out.entry((m, id)).or_insert_with(|| Self::lost(&id)); }
        }
        Ok(out)
    }
    /// The form of a name and its parameters, as the module of the manager wants them.
    pub fn which_form(&self, name: &str, params: &Value) -> Res<(Found, Value)> {
        let found = self.find_form(name)?;
        let p: Vec<&str> = name.split('.').map(str::trim).collect();
        // a form that is named by its own name is that form
        let which = match p[..] { [_, _] => "формаобъекта".to_string(), [_, _, w] => w.to_lowercase(), _ => return Ok((found, params.clone())) };
        let Some(m) = self.object_by(&p[0].to_lowercase(), &p[1].to_lowercase()) else { return Ok((found, params.clone())) };
        let o = self.meta(m);
        if !o.own().1 { return Ok((found, params.clone())) }
        const WORDS: [(&str, &str, &str, &str); 6] = [("ФормаОбъекта", "ObjectForm", "форма", "form"), ("ФормаОбъекта", "ObjectForm", "формаобъекта", "objectform"), ("ФормаСписка", "ListForm", "формасписка", "listform"), ("ФормаВыбора", "ChoiceForm", "формавыбора", "choiceform"), ("ФормаГруппы", "FolderForm", "формагруппы", "folderform"), ("ФормаЗаписи", "RecordForm", "формазаписи", "recordform")];
        let w = WORDS.iter().find(|w| w.2 == which || w.3 == which).unwrap_or(&WORDS[0]);
        let english = self.meta_module(m, true)?.is_some_and(|x| x.method(FORM[0]).is_none());
        let given = if matches!(params, Value::Obj(_)) { params.clone() } else { Value::obj(Obj::Struct(Default::default())) };
        let mut a = vec![Value::str(if english { w.1 } else { w.0 }), given, Value::Undefined, Value::Undefined, Value::Bool(true)];
        if self.manager_event(m, FORM, &mut a)?.is_none() || truth(&a[4])? || matches!(a[2], Value::Undefined) { return Ok((found, a.swap_remove(1))) }
        let own = self.text(&a[2])?;
        Ok((self.find_form(&if own.contains('.') { own } else { format!("{}.{}.Форма.{own}", o.word(), o.name) })?, a.swap_remove(1)))
    }
    /// The module of the manager has a form of its own for choosing.
    pub(crate) fn gives_choice(&self, m: usize) -> bool {
        let o = self.meta(m);
        let name = format!("{}.{}.ФормаВыбора", o.kind.ru(), o.name);
        o.own().1 && match (self.which_form(&name, &Value::Undefined), self.find_form(&name)) { (Ok((Found::Form(a, ..), _)), Ok(Found::Form(b, ..))) => a != b, (Ok((Found::Form(..), _)), _) => true, _ => false }
    }
    /// The configuration gives a form for this name.
    /// A module that fails to say which one gives it, too: who opens the form then gets the error and can show it.
    pub fn has_form(&self, name: &str) -> bool { match self.which_form(name, &Value::Undefined) { Ok((f, _)) => matches!(f, Found::Form(..)), Err(_) => self.find_form(name).is_ok() } }
}
