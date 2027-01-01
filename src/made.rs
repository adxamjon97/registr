//! Forms made from the metadata: `ПолучитьФорму` of an object that has none of its own, and the help of the configuration.
//! The description is written as `Form.xml` is and read by the same reader, so a module does with such a form all that it does with others.
use crate::form::form;
use crate::interp::{struct_put, Interp, Res};
use crate::meta::{Field, Kind, MetaObj, Role};
use crate::objects::Obj;
use crate::ui::visible;
use crate::value::Value;
use std::cell::RefCell;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The folder such a form would lie in: no file can have this name.
const MARK: &str = "\0";
const HELP: &str = "\0help";
const HEAD: &str = r#"<Form xmlns="http://v8.1c.ru/8.3/xcf/logform" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:cfg="http://v8.1c.ru/8.1/data/enterprise/current-config" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">"#;
fn safe(t: &str) -> String { t.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;") }
/// A field of a form: `path` is where its value lies.
fn field(out: &mut String, name: &str, path: &str, f: &Field) {
    let tag = if f.ty.boolean && f.ty.str.is_none() && f.ty.num.is_none() && f.ty.refs.is_empty() { "CheckBoxField" } else { "InputField" };
    let _ = write!(out, r#"<{tag} name="{name}{0}" id="1"><DataPath>{path}.{0}</DataPath></{tag}>"#, safe(&f.name));
}

impl Interp {
    /// The text of a form that `made_dir` has named; `None`: the form lies in a file.
    pub(crate) fn made_text(&self, dir: &Path, meta: Option<usize>) -> Option<String> {
        let name = dir.file_name()?.to_str()?;
        if name == HELP { return Some(format!(r#"{HEAD}<ChildItems><FormattedDocumentField name="Справка" id="1"><DataPath>Справка</DataPath><TitleLocation>None</TitleLocation><ReadOnly>true</ReadOnly></FormattedDocumentField></ChildItems><Attributes><Attribute name="Справка" id="1"><Type><v8:Type>fd:FormattedDocument</v8:Type></Type></Attribute></Attributes></Form>"#)) }
        let which: usize = name.strip_prefix(MARK)?.parse().ok()?;
        let o = self.meta(meta?);
        Some(if matches!(which, 1 | 2) { self.made_list(o) } else { self.made_thing(o) })
    }
    fn made_dir(&self, meta: usize, which: usize) -> PathBuf { self.meta(meta).dir.join(format!("Forms/{MARK}{which}")) }
    fn made_list(&self, o: &MetaObj) -> String {
        let mut items = String::new();
        let mut columns: Vec<&Field> = o.fields.iter().filter(|f| visible(f) || o.kind.register() && !f.ty.store).collect();
        // a record is found by its dimensions: they go before what it holds
        if o.kind.register() { columns.sort_by_key(|f| match f.role { Role::Std => 0, Role::Dim => 1, Role::Res => 2, _ => 3 }) }
        for column in columns {
            // a register by days or months has no time to show
            let days = if column.low == "период" && !matches!(o.period, "" | "секунда") { "<Format><v8:item><v8:lang>ru</v8:lang><v8:content>ДЛФ=D</v8:content></v8:item></Format>" } else { "" };
            let _ = write!(items, r#"<LabelField name="Список{0}" id="1"><DataPath>Список.{0}</DataPath>{days}</LabelField>"#, safe(&column.name));
        }
        format!(r#"{HEAD}<ChildItems><Table name="Список" id="1"><DataPath>Список</DataPath><ChildItems>{items}</ChildItems></Table></ChildItems><Attributes><Attribute name="Список" id="1"><Type><v8:Type>cfg:DynamicList</v8:Type></Type><MainAttribute>true</MainAttribute><Settings xsi:type="DynamicList"><MainTable>{}.{}</MainTable></Settings></Attribute></Attributes></Form>"#, o.kind.tag(), o.name)
    }
    fn made_thing(&self, o: &MetaObj) -> String {
        let (main, holds) = match o.kind { k if k.register() => ("Запись", "RecordManager"), Kind::Report => ("Отчет", "Object"), _ => ("Объект", "Object") };
        let mut items = String::new();
        o.fields.iter().filter(|f| visible(f) || o.kind.register() && !f.ty.store).for_each(|f| field(&mut items, "", main, f));
        for t in &o.tabs {
            let _ = write!(items, r#"<Table name="{0}" id="1"><DataPath>{main}.{0}</DataPath><ChildItems>"#, safe(&t.name));
            t.fields.iter().filter(|f| f.role != Role::Std && !f.ty.store).for_each(|f| field(&mut items, &t.name, &format!("{main}.{}", t.name), f));
            items.push_str("</ChildItems></Table>");
        }
        format!(r#"{HEAD}<ChildItems>{items}</ChildItems><Attributes><Attribute name="{main}" id="1"><Type><v8:Type>cfg:{}{holds}.{}</v8:Type></Type><MainAttribute>true</MainAttribute><SavedData>true</SavedData></Attribute></Attributes></Form>"#, o.kind.tag(), o.name)
    }
    /// The form of an object that has none of its own.
    pub(crate) fn made_form(&self, meta: usize, which: usize, name: &str, params: &Value) -> Res<Option<Rc<Obj>>> {
        let o = self.meta(meta);
        let word = ["ФормаОбъекта", "ФормаСписка", "ФормаВыбора", "ФормаГруппы"][which.min(3)];
        self.form_in(&self.made_dir(meta, which), Some(meta), &format!("{}.{}.{word}", o.word(), o.name), name, params)
    }
    /// `ПолучитьФорму`: any form that `ОткрытьФорму` knows, created and not shown.
    pub(crate) fn got_form(&self, name: &str, params: &Value) -> Res<Option<Rc<Obj>>> {
        let (found, params) = self.which_form(name, params)?;
        match found {
            crate::form::Found::Plain(m, which) => self.made_form(m, which, name, &params),
            found => Ok(self.form_from(found, name, &params)?.flatten()),
        }
    }
    /// `Справочники.Товары.ПолучитьФорму("ФормаСписка", Параметры, Владелец)`
    pub(crate) fn form_of_manager(&self, meta: usize, a: &[Value]) -> Res {
        let given = |i: usize| crate::jobs::given(a, i).filter(|v| !matches!(v, Value::Undefined));
        let o = self.meta(meta);
        let t = given(0).map_or(Ok(String::new()), |v| self.text(v))?;
        let low = t.trim().to_lowercase();
        let usual = matches!(&*low, "" | "форма" | "form" | "формаобъекта" | "objectform" | "формазаписи" | "recordform" | "формасписка" | "listform" | "формавыбора" | "choiceform" | "формагруппы" | "folderform" | "формаотчета" | "reportform" | "форманастроек" | "settingsform" | "формаварианта" | "variantform");
        // the manager without a word gives the list, a report or a processor its only form
        let word = if low.is_empty() { if matches!(o.kind, Kind::Report | Kind::Processor) { "Форма" } else { "ФормаСписка" } } else { t.trim() };
        let own = || crate::metadata::names(&o.dir.join("Forms")).iter().any(|f| f.to_lowercase() == low);
        let name = if usual && !own() { format!("{}.{}.{word}", o.word(), o.name) } else { format!("{}.{}.Форма.{word}", o.word(), o.name) };
        let Some(f) = self.got_form(&name, given(1).unwrap_or(&Value::Undefined))? else { return Ok(Value::Undefined) };
        *form(&f).owner.borrow_mut() = given(2).cloned().unwrap_or(Value::Undefined);
        Ok(Value::Obj(f))
    }
    /// A window with the help of the configuration.
    pub(crate) fn show_help(&self, title: &str, html: &str) -> Res<()> {
        let s = RefCell::new(vec![]);
        struct_put(&s, "Раздел", Value::str(title))?;
        let Some(f) = self.form_in(&self.cfg.root.join(HELP), None, "Справка", "Справка", &Value::obj(Obj::Struct(s)))? else { return Ok(()) };
        let doc = self.create("форматированныйдокумент", &[])?;
        self.call_method(&doc, "УстановитьHTML", vec![Value::str(html), Value::obj(Obj::Struct(Default::default()))])?;
        self.set(&Value::Obj(f.clone()), "справка", doc)?;
        self.set(&Value::Obj(f.clone()), "заголовок", Value::str(&if title.is_empty() { "Справка".to_string() } else { format!("{}: справка", title) }))?;
        self.show_form(&f).map(|_| ())
    }
}
