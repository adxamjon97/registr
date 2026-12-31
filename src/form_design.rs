//! A picture of a form for its editor: the form as it stands in a text that may not be saved yet, with values of a sample. No module runs, no base is read.
use crate::form::{Attr, Def, Holds, form, made_form, made_list};
use crate::interp::{Interp, Res};
use crate::meta::{Config, Field, Kind, MetaObj, Role, Tab, Ty};
use crate::objects::{Obj, Rows, Table};
use crate::value::Value;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

/// Rows of a table in the picture.
const ROWS: usize = 2;
/// The number of a sample is the last byte of its id.
fn sample_id(row: usize) -> [u8; 16] { let mut id = [0x53; 16]; id[15] = row as u8 + 1; id }
pub(crate) fn sample_text(o: &MetaObj, id: &[u8; 16]) -> String {
    let title = if o.synonym.is_empty() { crate::ui::label(&o.name) } else { o.synonym.clone() };
    if matches!(o.kind, Kind::Document | Kind::Process) { format!("{title} {:09}", id[15]) } else { format!("{title} {}", id[15]) }
}
/// A value a field may have, so that its place in the form is seen. A free text stays empty.
fn sample(cfg: &Config, low: &str, title: &str, ty: &Ty, role: Role, row: usize) -> Value {
    if let Some(m) = ty.refs.iter().copied().find(|m| !cfg.objects[*m].kind.listed() || !cfg.objects[*m].values.is_empty()) {
        // the parent of a thing is empty most of the time
        if low == "родитель" { return crate::db::default(ty) }
        let o = &cfg.objects[m];
        return Value::Ref(m, if o.kind.listed() { o.values[row % o.values.len()].2 } else { sample_id(row) });
    }
    if ty.date { return Value::Date(crate::value::now() / 60 * 60 - row as i64 * 86_400) }
    if ty.num.is_some() {
        let n = if low == "номерстроки" { row as i64 + 1 } else if low.contains("колич") || low.contains("qty") { 2 - row as i64 % 2 } else { 1200 * (row as i64 + 1) };
        return crate::db::fit(ty, &Value::Num(n.into()))
    }
    if ty.str.is_some() {
        let std = matches!(role, Role::Std);
        return Value::str(&match low { "код" | "номер" if std => format!("{:09}", row + 1), "наименование" => format!("{title} {}", row + 1), _ if row_text(low) => format!("{title} {}", row + 1), _ => return crate::db::fit(ty, &Value::str("")) })
    }
    crate::db::default(ty)
}
fn row_text(low: &str) -> bool { ["наименование", "представление", "имя", "артикул"].iter().any(|w| low.starts_with(w) || low.ends_with(w)) }

/// Draws forms of one configuration.
pub struct Design { pub interp: Interp }
impl Design {
    pub fn new(cfg: Arc<Config>) -> Result<Self, String> {
        let interp = Interp::around(cfg, crate::db::Db::open(":memory:")?, crate::jobs::Here::new(":memory:"), None);
        interp.drawn.set(true);
        Ok(Self { interp })
    }
    /// The form of a text. `dir`: its folder; `meta`: the object it is of; `name`: `Документ.Реализация.Форма.ФормаДокумента`.
    pub fn form(&self, dir: &Path, meta: Option<usize>, name: &str, text: &str) -> Result<Rc<Obj>, String> { self.made(dir, meta, name, text).map_err(|x| x.to_string()) }
    fn made(&self, dir: &Path, meta: Option<usize>, name: &str, text: &str) -> Res<Rc<Obj>> {
        let i = &self.interp;
        let mut def = i.def_of(dir, meta, name, text)?;
        // handlers are in the module, which does not run
        if let Some(d) = Rc::get_mut(&mut def) { d.items.iter_mut().for_each(|x| x.events.clear()) }
        let mut values = vec![];
        for a in &def.attrs { let v = self.value(&def, a)?; if !a.sub.is_empty() { i.dressed(a, &v)? } values.push(v) }
        let f = made_form(&def, values, Rc::new(Obj::Struct(Default::default())), false);
        // the first row is the current one in the work of a person, here nothing is chosen
        form(&f).open.set(true);
        Ok(f)
    }
    fn value(&self, def: &Def, a: &Attr) -> Res {
        let i = &self.interp;
        let cfg = &i.cfg;
        let of = |f: &Field, row: usize| sample(cfg, &f.low, &f.label(), &f.ty, f.role, row);
        Ok(match a.holds {
            Holds::Object(m) => {
                let o = i.bare_data(m, None)?;
                if let Obj::Data(d) = &*o {
                    let meta = &cfg.objects[m];
                    for (v, f) in d.fields.borrow_mut().iter_mut().zip(&meta.fields) { if f.low != "ссылка" { *v = of(f, 0) } }
                    // it was written once: commands of a thing that is there are seen
                    for (s, t) in d.tabs.iter().zip(&meta.tabs) { self.fill(s, t) }
                }
                Value::Obj(o)
            }
            Holds::Record(m) => { let r = i.new_record(m, None); for (v, f) in r.fields.borrow_mut().iter_mut().zip(&cfg.objects[m].fields) { *v = of(f, 0) } Value::obj(Obj::Record(r)) }
            Holds::Set(m) => { let s = i.new_set(m, None); if let Obj::RecordSet(x) = &*s { for row in 0..ROWS { let r = i.new_record(m, None); for (v, f) in r.fields.borrow_mut().iter_mut().zip(&cfg.objects[m].fields) { *v = of(f, row) } x.rows.borrow_mut().push(Rc::new(Obj::Record(r))) } } Value::Obj(s) }
            Holds::Constants => { let s = std::cell::RefCell::new(vec![]); for o in cfg.objects.iter().filter(|o| o.kind == Kind::Constant) { if let Some(f) = o.fields.first() { crate::interp::struct_put(&s, &o.name, sample(cfg, &o.low, &o.synonym, &f.ty, f.role, 0))? } } Value::obj(Obj::Struct(s)) }
            Holds::List => self.list(def, a),
            Holds::Table => { let t = Table::default(); t.cols.borrow_mut().extend(a.cols.iter().map(crate::branches::col)); for row in 0..ROWS { t.push(a.cols.iter().map(|f| of(f, row)).collect()); } Value::obj(Obj::Table(t)) }
            Holds::Tree => crate::aspects::made(i, "ValueTree", &a.cols)?,
            Holds::Choice => Value::obj(Obj::Choice(crate::form::choice_table())),
            Holds::Value => sample(cfg, &a.low, &if a.title.is_empty() { crate::ui::label(&a.name) } else { a.title.clone() }, &a.ty, Role::Attr, 0),
            Holds::Sheet => Value::obj(Obj::Sheet(Default::default())),
            Holds::Text => Value::obj(Obj::Text(Default::default())),
            Holds::Unknown => crate::aspects::made(i, &a.tag, &a.cols)?,
        })
    }
    fn fill(&self, set: &Rc<Obj>, t: &Tab) {
        let Obj::RecordSet(s) = &**set else { return };
        for row in 0..ROWS {
            let r = self.interp.new_record(s.meta, s.tab);
            for (v, f) in r.fields.borrow_mut().iter_mut().zip(&t.fields) { *v = sample(&self.interp.cfg, &f.low, &f.label(), &f.ty, f.role, row) }
            s.rows.borrow_mut().push(Rc::new(Obj::Record(r)));
        }
    }
    /// A dynamic list has the columns that elements show, for its query is not run.
    fn list(&self, def: &Def, a: &Attr) -> Value {
        let cfg = &self.interp.cfg;
        let l = a.list.clone().unwrap_or_default();
        let meta = l.table.map(|m| &cfg.objects[m]);
        let mut cols: Vec<(String, Ty, Role, String)> = meta.into_iter().flat_map(|o| &o.fields).map(|f| (f.low.clone(), f.ty.clone(), f.role, f.label())).collect();
        let begins = format!("{}.", a.low);
        for x in &def.items { if let Some(n) = x.path.strip_prefix(&begins).map(|r| r.split('.').next().unwrap_or(r)) { if !cols.iter().any(|c| c.0 == n || crate::meta::std_en(&c.0) == Some(n)) { cols.push((n.into(), Ty::text(50), Role::Attr, if x.title.is_empty() { x.name.clone() } else { x.title.clone() })) } } }
        let rows: Vec<Vec<Value>> = (0..ROWS + 1).map(|row| cols.iter().map(|(low, ty, role, title)| match (low.as_str(), l.table) { ("ссылка", Some(m)) => Value::Ref(m, sample_id(row)), _ => sample(cfg, low, title, ty, *role, row) }).collect()).collect();
        let v = made_list(l, crate::aspects::list_composer(None));
        if let Value::Obj(o) = &v { if let Obj::List(l) = &**o {
            l.count.set(rows.len());
            l.stale.set(false);
            *l.rows.borrow_mut() = Rc::new(Rows { cols: cols.into_iter().map(|c| (c.0, c.1)).collect(), rows, ..Default::default() });
        } }
        v
    }
}
