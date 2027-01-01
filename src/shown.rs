//! How the elements of a form look: colours and fonts of the form and of its module, the conditional appearance of a form and of its lists, pictures of the configuration.
use crate::dcs::{part_of, Part};
use crate::dcs_run::{elements, empty, path_of};
use crate::form::{form, Item};
use crate::interp::Interp;
use crate::meta::{child, Config};
use crate::objects::Obj;
use crate::picture::Image;
use crate::sheet::Font;
use crate::value::Value;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::rc::Rc;

/// What differs from the usual look of an element.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dress { pub fore: Option<[u8; 3]>, pub back: Option<[u8; 3]>, pub font: Option<Font>, pub visible: Option<bool>, pub enabled: Option<bool>, pub read_only: Option<bool>, pub text: Option<String>, pub format: Option<String> }
/// An element of `УсловноеОформление` ready to be asked. `table`: it belongs to the list of this table.
pub struct Rule { table: Option<usize>, fields: Vec<String>, filter: Value, look: Vec<(String, Value)> }

/// The child elements with looks in the file of a form, and the names they are kept under.
const TOLD: [(&str, &str); 9] = [("RowsPicture", "картинкастрок"), ("TextColor", "цветтекста"), ("BackColor", "цветфона"), ("TitleTextColor", "цветтекстазаголовка"), ("Font", "шрифт"), ("TitleFont", "шрифтзаголовка"), ("Picture", "картинка"), ("ValuesPicture", "картинказначений"), ("HeaderPicture", "картинкашапки")];
/// Colours, fonts and pictures of an element or of a command.
pub(crate) fn read(cfg: &Config, n: roxmltree::Node, to: &mut Vec<(String, Value)>) {
    for (tag, low) in TOLD {
        let Some(c) = child(n, tag) else { continue };
        let v = match tag {
            "Picture" | "RowsPicture" | "ValuesPicture" | "HeaderPicture" => child(c, "Ref").and_then(|r| r.text()).map(|t| Value::Sys("Картинка".into(), t.trim().rsplit('.').next().unwrap_or("").into())),
            "Font" | "TitleFont" => Some(crate::sheet::font_node(cfg, c)),
            _ => crate::sheet::color(cfg, c.text().unwrap_or("")).map(crate::sheet::color_value),
        };
        if let Some(v) = v { to.push((low.into(), v)) }
    }
    if let Some(t) = child(n, "Representation").and_then(|c| c.text()) {
        let low = t.trim().to_lowercase();
        // one word, three enumerations
        let v = [("ОтображениеКнопки", if low == "textpicture" { "pictureandtext" } else { &*low }), ("ОтображениеОбычнойГруппы", &low), ("ОтображениеТаблицы", &low)].into_iter().find_map(|(e, l)| Some(Value::Sys(e.into(), crate::builtins::enum_value(e, l)?.into())));
        if let Some(v) = v { to.push(("отображение".into(), v)) }
    }
    if let Some(p) = child(n, "RowPictureDataPath").and_then(|c| c.text()) { to.push(("\0rowpicture".into(), Value::str(&p.trim().to_lowercase()))) }
    if child(n, "Collapsed").and_then(|c| c.text()).map(str::trim) == Some("true") { to.push(("\0hidden".into(), Value::Bool(true))) }
}
/// `Отображение` that sets a group off from the others: `СлабоеВыделение`, `ОбычноеВыделение`, `СильноеВыделение`. Only when the form says so.
pub fn set_off(i: &Item) -> bool { i.what == crate::form::What::Group && matches!(word(i, "отображение"), "СлабоеВыделение" | "ОбычноеВыделение" | "СильноеВыделение") }
/// A group that folds: `Some(true)` when it is folded. Those that pop up are folded until someone asks.
pub fn folded(i: &Item) -> Option<bool> {
    if i.what != crate::form::What::Group || i.title.is_empty() && !i.look.iter().any(|x| x.0 == "\0hidden") { return None }
    let up = match word(i, "поведение") { "Свертываемая" => false, "Всплывающая" => true, _ => return None };
    Some(i.look.iter().rev().find(|x| x.0 == "\0hidden").map_or(up, |x| matches!(x.1, Value::Bool(true))))
}
/// The person folds a group or opens it.
pub fn fold(o: &Rc<Obj>, item: usize, shut: bool) { let i = &mut form(o).items.borrow_mut()[item]; i.look.retain(|x| x.0 != "\0hidden"); i.look.push(("\0hidden".into(), Value::Bool(shut))) }
pub(crate) fn color(cfg: &Config, v: &Value) -> Option<[u8; 3]> {
    thread_local!(static SEEN: RefCell<HashMap<String, Option<[u8; 3]>>> = RefCell::default());
    let Value::Sys(k, c) = v else { return None };
    if &**k != "Цвет" || c.is_empty() { return None }
    // an element of style is a file: it is read once
    if !c.starts_with("style:") { return crate::sheet::color(cfg, c) }
    SEEN.with(|s| *s.borrow_mut().entry(format!("{}\0{c}", cfg.root.display())).or_insert_with(|| crate::sheet::color(cfg, c)))
}
fn font(v: &Value) -> Option<Font> { match v { Value::Sys(k, f) if &**k == "Шрифт" => crate::sheet::font_of(f), _ => None } }
fn yes(v: &Value) -> Option<bool> { if let Value::Bool(b) = v { Some(*b) } else { None } }

impl Interp {
    /// The conditional appearance of a form and of its lists, in the order it is put on.
    pub fn rules(&self, o: &Rc<Obj>) -> Vec<Rule> {
        let mut out = vec![];
        let mut take = |table: Option<usize>, all: &Value| for x in part_of(all).map(Part::list).unwrap_or_default() {
            let Some(p) = part_of(&x).filter(|p| p.used()) else { continue };
            let fields = p.inside("поля").iter().filter_map(|f| path_of(&part_of(f).filter(|f| f.used())?.at("поле"))).map(|f| f.to_lowercase()).collect();
            let look: Vec<(String, Value)> = p.inside("оформление").iter().filter_map(|v| { let v = part_of(v).filter(|v| v.used())?; Some((v.str("параметр").to_lowercase(), v.at("значение"))) }).collect();
            if !look.is_empty() { out.push(Rule { table, fields, filter: p.at("отбор"), look }) }
        };
        let f = form(o);
        // what nobody has touched stays in the file of the form
        let own = f.more.borrow().iter().chain(&f.def.more).find(|x| x.0 == "условноеоформление").map(|x| x.1.clone());
        if let Some(v) = own { take(None, &v) }
        let tables: Vec<usize> = f.items.borrow().iter().enumerate().filter(|x| x.1.what == crate::form::What::Table && !x.1.gone).map(|x| x.0).collect();
        for t in tables { if let Ok(Some(l)) = self.list_of(o, t) { if let Obj::List(l) = &*l { for s in crate::aspects::settings_of(l).iter().filter_map(part_of) { take(Some(t), &s.at("условноеоформление")) } } } }
        // a module that dresses the rows itself is asked as the rules are
        for t in form(o).items.borrow().iter().enumerate().filter(|x| x.1.what == crate::form::What::Table).map(|x| x.0) { if self.gives(o, t) { out.push(Rule { table: Some(t), fields: vec![], filter: Value::Undefined, look: vec![] }) } }
        out
    }
    /// `СтандартнаяКартинка` of a row of a list, when it says something: a folder, marked for deletion, posted.
    pub fn row_state(&self, o: &Rc<Obj>, t: usize, row: usize) -> &'static str {
        let tp = { let i = &form(o).items.borrow()[t]; match i.look.iter().rev().find(|x| x.0 == "\0rowpicture") { Some((_, Value::Str(p))) if ["стандартнаякартинка", "defaultpicture"].iter().any(|x| p.ends_with(x)) => i.path.clone(), Some(_) => return "", None => i.path.clone() } };
        // a list of documents shows what they are, asked or not
        if form(o).items.borrow()[t].look.iter().all(|x| x.0 != "\0rowpicture") && !self.list_of_documents(o, t) { return "" }
        let on = |n: &str| matches!(self.value_at(o, &format!("{tp}.{n}"), Some(t), Some(row)), Ok(Value::Bool(true)));
        if on("пометкаудаления") { "deleted" } else if on("этогруппа") { "folder" } else if on("проведен") { "posted" } else if matches!(self.value_at(o, &format!("{tp}.проведен"), Some(t), Some(row)), Ok(Value::Bool(false))) && self.list_may_post(o, t) { "written" } else { "" }
    }
    /// `ПутьКДаннымКартинкиСтроки` of a table: the picture of a row and the strip it is taken from.
    pub fn row_picture(&self, o: &Rc<Obj>, t: usize, row: usize) -> Option<(Value, Value)> {
        let (path, strip) = { let i = &form(o).items.borrow()[t]; let at = |n: &str| i.look.iter().rev().find(|x| x.0 == n).map(|x| x.1.clone()); (at("\0rowpicture")?, at("картинкастрок").unwrap_or(Value::Undefined)) };
        let Value::Str(path) = path else { return None };
        if ["стандартнаякартинка", "defaultpicture"].iter().any(|x| path.ends_with(x)) { return None }
        Some((self.value_at(o, &path, Some(t), Some(row)).ok()?, strip))
    }
    /// How an element looks now; `row`: of its table.
    pub fn dress(&self, o: &Rc<Obj>, rules: &[Rule], item: usize, row: Option<usize>) -> Dress {
        let i = form(o).items.borrow()[item].clone();
        let mut d = Dress::default();
        for (k, v) in &i.look { match k.as_str() { "цветтекста" | "textcolor" => d.fore = color(&self.cfg, v), "цветфона" | "backcolor" => d.back = color(&self.cfg, v), "шрифт" | "font" => d.font = font(v), _ => {} } }
        if rules.is_empty() { return d }
        let table = self.table_of(o, item);
        let tp = table.map(|t| form(o).items.borrow()[t].path.clone()).unwrap_or_default();
        let col = i.path.strip_prefix(&*tp).map_or("", |c| c.trim_start_matches('.')).to_string();
        if let (Some(t), Some(n)) = (table.filter(|t| self.gives(o, *t)), row) { if let Ok(Some(l)) = self.list_of(o, t) { if let Obj::List(l) = &*l { for (k, v) in [l.said(n, &col), if i.low == col { vec![] } else { l.said(n, &i.low) }].concat() { self.wear(&mut d, &k, &v, &|_| Value::Undefined) } } } }
        for r in rules {
            if r.table.is_some() && r.table != table { continue }
            let mine = |f: &String| if r.table.is_some() { *f == col } else { *f == i.low || self.holds_item(o, item, f) };
            if !r.fields.is_empty() && !r.fields.iter().any(mine) { continue }
            // a rule for rows says nothing of the table without a row
            if r.table.is_some() && row.is_none() { continue }
            let at = |p: &str| -> Value {
                let low = p.to_lowercase();
                match (r.table, row) {
                    (Some(t), Some(n)) => self.value_at(o, &format!("{tp}.{low}"), Some(t), Some(n)),
                    (_, Some(n)) if !tp.is_empty() && low.strip_prefix(&*tp).is_some_and(|x| x.starts_with('.')) => self.value_at(o, &low, table, Some(n)),
                    _ => self.value_at(o, &low, None, None),
                }.unwrap_or(Value::Undefined)
            };
            if !self.holds(&r.filter, &at) { continue }
            for (k, v) in &r.look { self.wear(&mut d, k, v, &at) }
        }
        d
    }
    /// One word of a look; `at` gives the fields of a text.
    fn wear(&self, d: &mut Dress, k: &str, v: &Value, at: &dyn Fn(&str) -> Value) {
        match k {
            "цветтекста" | "textcolor" => d.fore = color(&self.cfg, v).or(d.fore), "цветфона" | "backcolor" => d.back = color(&self.cfg, v).or(d.back), "шрифт" | "font" => d.font = font(v).or(d.font.take()),
            "видимость" | "visible" => d.visible = yes(v), "доступность" | "enabled" => d.enabled = yes(v), "толькопросмотр" | "readonly" => d.read_only = yes(v),
            "текст" | "text" => d.text = Some(self.text(&match path_of(v) { Some(p) => at(&p), None => v.clone() }).unwrap_or_default()),
            "формат" | "format" => d.format = self.text(v).ok(),
            _ => {}
        }
    }
    /// A group named in a rule means everything inside.
    fn holds_item(&self, o: &Rc<Obj>, mut k: usize, low: &str) -> bool { let i = form(o).items.borrow(); while k != 0 { k = i[k].parent; if i[k].low == low { return k != 0 } } false }
    /// Whether a filter lets a thing through; `at` gives its fields.
    fn holds(&self, filter: &Value, at: &dyn Fn(&str) -> Value) -> bool { part_of(filter).map(Part::list).unwrap_or_default().iter().all(|x| self.holds_one(x, at)) }
    pub(crate) fn holds_one(&self, x: &Value, at: &dyn Fn(&str) -> Value) -> bool {
        let Some(p) = part_of(x).filter(|p| p.used()) else { return true };
        if p.kind != "ЭлементОтбораКомпоновкиДанных" {
            let v: Vec<bool> = p.list().iter().filter(|x| part_of(x).is_some_and(Part::used)).map(|x| self.holds_one(x, at)).collect();
            return match p.str("типгруппы").as_str() { "ГруппаИли" => v.is_empty() || v.contains(&true), "ГруппаНе" => !v.iter().all(|x| *x), _ => v.iter().all(|x| *x) };
        }
        let side = |v: Value| match path_of(&v) { Some(f) => at(&f), None => v };
        let (l, r) = (side(p.at("левоезначение")), side(p.at("правоезначение")));
        let nothing = |v: &Value| matches!(v, Value::Null | Value::Undefined);
        let same = |a: &Value, b: &Value| a.eq(b) || nothing(a) && nothing(b);
        let any = |v: &Value| elements(&r).unwrap_or_else(|| vec![r.clone()]).iter().any(|x| same(x, v));
        let under = || { let mut v = l.clone(); for _ in 0..50 { if any(&v) { return true } if empty(&v) { break } match self.get(&v, "родитель") { Ok(x) => v = x, Err(_) => break } } false };
        let words = || (self.text(&l).unwrap_or_default().to_lowercase(), self.text(&r).unwrap_or_default().to_lowercase());
        match p.str("видсравнения").as_str() {
            "Равно" | "" => same(&l, &r), "НеРавно" => !same(&l, &r), "Заполнено" => !empty(&l), "НеЗаполнено" => empty(&l),
            "Больше" => !nothing(&l) && l.order(&r) == Ordering::Greater, "БольшеИлиРавно" => !nothing(&l) && l.order(&r) != Ordering::Less, "Меньше" => !nothing(&l) && l.order(&r) == Ordering::Less, "МеньшеИлиРавно" => !nothing(&l) && l.order(&r) != Ordering::Greater,
            "ВСписке" => any(&l), "НеВСписке" => !any(&l), "ВИерархии" | "ВСпискеПоИерархии" => under(), "НеВИерархии" | "НеВСпискеПоИерархии" => !under(),
            "Содержит" => { let (a, b) = words(); a.contains(&b) } "НеСодержит" => { let (a, b) = words(); !a.contains(&b) } "НачинаетсяС" => { let (a, b) = words(); a.starts_with(&b) } "НеНачинаетсяС" => { let (a, b) = words(); !a.starts_with(&b) }
            _ => false,
        }
    }
    /// The colour and the font of the heading of an element.
    pub fn title_dress(&self, i: &Item) -> Dress {
        let mut d = Dress::default();
        for (k, v) in &i.look { match k.as_str() { "цветтекстазаголовка" | "titletextcolor" => d.fore = color(&self.cfg, v), "шрифтзаголовка" | "titlefont" => d.font = font(v), _ => {} } }
        d
    }
    /// The pixels of a picture a form shows: of the configuration, or given by a module. `None`: there is none, or it is one of the platform and only its name is known.
    pub fn picture_seen(&self, v: &Value) -> Option<Rc<Image>> {
        let v = match v { Value::Str(s) if s.is_empty() => return None, Value::Str(s) if s.starts_with("e1cib/tempstorage/") => self.stored(s)?, v => v.clone() };
        crate::sheet::picture_of(self, &v).ok().flatten()
    }
    fn stored(&self, a: &str) -> Option<Value> { self.client("получитьизвременногохранилища", &mut [Value::str(a)]).or_else(|| self.builtin("получитьизвременногохранилища", &mut [Value::str(a)])).and_then(|r| r.ok()) }
}
/// The name of a picture, when it is one of a library.
pub fn picture_name(v: &Value) -> Option<&str> { match v { Value::Sys(k, n) if &**k == "Картинка" => Some(n), _ => None } }
/// `ОтображениеПодсказки`, `Отображение` and the like: the name of the value.
pub fn word<'a>(i: &'a Item, low: &str) -> &'a str { i.look.iter().find(|x| x.0 == low).map_or("", |x| if let Value::Sys(_, n) = &x.1 { n } else { "" }) }
