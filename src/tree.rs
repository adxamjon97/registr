//! `ДеревоЗначений`: its rows are value tables under each other, with one list of columns.
use crate::db;
use crate::interp::{idx, truth, Interp, Res};
use crate::lexer::Sym;
use crate::meta::Ty;
use crate::objects::*;
use crate::value::Value;
use std::cell::RefCell;
use std::rc::Rc;

fn given(a: &[Value], i: usize) -> Option<&Value> { a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted")) }
fn need(a: &[Value], i: usize) -> Res<&Value> { given(a, i).ok_or_else(|| "Недостаточно фактических параметров".into()) }
fn under(r: &Obj) -> Option<&Branch> { if let Obj::Leaf(l) = r { if let Obj::Branch(b) = &*l.rows { return Some(b); } } None }

/// A new row that stands nowhere yet.
fn leaf(cols: &Cols, cells: Vec<Value>, up: Option<Up>) -> Rc<Obj> {
    Rc::new_cyclic(|me| Obj::Leaf(Leaf { cols: cols.clone(), cells: crate::look::Cells::new(cells), up: RefCell::new(up), rows: branch(cols, Some(me.clone())) }))
}
fn branch(cols: &Cols, owner: Option<Up>) -> Rc<Obj> { Rc::new(Obj::Branch(Branch { rows: Table { cols: cols.clone(), ..Default::default() }, owner })) }
pub(crate) fn new_tree(cols: Vec<Col>) -> Obj { let cols: Cols = Rc::new(crate::look::Heads::new(cols)); let rows = branch(&cols, None); cols.settle_tree(&rows); Obj::Tree(Tree { cols, rows }) }
impl Branch {
    fn put(&self, at: usize, cells: Vec<Value>) -> Rc<Obj> {
        let r = leaf(&self.rows.cols, cells, self.owner.clone());
        self.rows.rows.borrow_mut().insert(at, r.clone());
        r
    }
    pub(crate) fn add(&self, cells: Vec<Value>) -> Rc<Obj> { let n = self.rows.rows.borrow().len(); self.put(n, cells) }
    /// All rows, a row before those under it.
    fn all(&self) -> Table {
        fn go(b: &Branch, out: &mut Vec<Rc<Obj>>) { for r in b.rows.rows.borrow().iter() { out.push(r.clone()); if let Some(b) = under(r) { go(b, out) } } }
        let mut out = vec![];
        go(self, &mut out);
        Table { cols: self.rows.cols.clone(), rows: Rc::new(out.into()), ..Default::default() }
    }
}
impl Tree {
    /// Its columns with all the rows, as `Колонки` of a table needs them.
    pub(crate) fn flat(&self) -> Table { match &*self.rows { Obj::Branch(b) => b.all(), _ => Table { cols: self.cols.clone(), ..Default::default() } } }
}
impl Leaf {
    /// The row above; None for a top one.
    fn parent(&self) -> Res<Option<Rc<Obj>>> {
        match &*self.up.borrow() { None => Ok(None), Some(w) => w.upgrade().map(Some).ok_or_else(|| "Дерево значений этой строки уже удалено".into()) }
    }
    fn level(&self) -> Res<i64> {
        let (mut n, mut up) = (0, self.parent()?);
        while let Some(r) = up { n += 1; up = match &*r { Obj::Leaf(l) => l.parent()?, _ => None }; }
        Ok(n)
    }
}

impl Interp {
    pub(crate) fn leaf_get(&self, l: &Leaf, low: &str) -> Res<Option<Value>> {
        Ok(match low {
            "родитель" | "parent" => Some(l.parent()?.map_or(Value::Undefined, Value::Obj)),
            "строки" | "rows" => Some(Value::Obj(l.rows.clone())),
            _ => crate::interp::col_at(&l.cols.borrow(), low).map(|i| l.cells.borrow()[i].clone()),
        })
    }
    pub(crate) fn leaf_set(&self, l: &Leaf, i: usize, v: &Value) -> Res<()> {
        let v = db::fit(&l.cols.borrow().get(i).ok_or("Индекс за границами")?.ty, v);
        l.cells.change(&l.cols)[i] = v;
        Ok(())
    }
    pub(crate) fn leaf_call(&self, l: &Leaf, low: &str, a: &[Value]) -> Res<Option<Value>> {
        Ok(Some(match low {
            // the data of a form name the same things in their own way
            "получитьэлементы" | "getitems" => Value::Obj(l.rows.clone()),
            "получитьродителя" | "getparent" => return self.leaf_get(l, "родитель"),
            "свойство" | "property" => Value::Bool(self.leaf_get(l, &self.text(need(a, 0)?)?.to_lowercase())?.is_some()),
            "уровень" | "level" => Value::int(l.level()?),
            "получить" | "get" => { let i = idx(need(a, 0)?)?; l.cells.borrow().get(i).cloned().ok_or("Индекс за границами")? }
            "установить" | "set" => { self.leaf_set(l, idx(need(a, 0)?)?, need(a, 1)?)?; Value::Undefined }
            _ => return Ok(None),
        }))
    }
    pub(crate) fn tree_call(&self, t: &Tree, low: &str, a: &[Value]) -> Res<Option<Value>> {
        if matches!(low, "получитьэлементы" | "getitems") { return Ok(Some(Value::Obj(t.rows.clone()))) }
        if matches!(low, "найтипоидентификатору" | "findbyid") {
            // a table where no row is current
            if matches!(a.first(), Some(Value::Undefined)) { return Ok(Some(Value::Undefined)) }
            fn seek(b: &Obj, id: usize) -> Option<Rc<Obj>> { let Obj::Branch(b) = b else { return None }; let all = b.rows.rows.borrow(); all.iter().find_map(|r| if crate::interp::row_id(r) == id { Some(r.clone()) } else if let Obj::Leaf(l) = &**r { seek(&l.rows, id) } else { None }) }
            return Ok(Some(seek(&t.rows, idx(need(a, 0)?)?).map_or(Value::Undefined, Value::Obj)));
        }
        let (only, names) = match low { "скопировать" | "copy" => (false, given(a, 1)), "скопироватьколонки" | "copycolumns" => (true, given(a, 0)), _ => return Ok(None) };
        if !only && given(a, 0).is_some_and(|v| !matches!(v, Value::Undefined)) { return Err("копирование отдельных строк дерева пока не поддерживается".into()); }
        let keep = self.cols(&Table { cols: t.cols.clone(), ..Default::default() }, names)?;
        let n = new_tree(keep.iter().map(|i| t.cols.borrow()[*i].clone()).collect());
        fn go(from: &Obj, to: &Obj, keep: &[usize]) {
            let (Obj::Branch(from), Obj::Branch(to)) = (from, to) else { return };
            for r in from.rows.rows.borrow().iter() {
                let Obj::Leaf(l) = &**r else { continue };
                let cells = { let c = l.cells.borrow(); keep.iter().map(|i| c[*i].clone()).collect() };
                if let Obj::Leaf(x) = &*to.add(cells) { go(&l.rows, &x.rows, keep) }
            }
        }
        if let (false, Obj::Tree(n)) = (only, &n) { go(&t.rows, &n.rows, &keep) }
        Ok(Some(Value::obj(n)))
    }
    /// Methods of `Строки`. Most are those of a value table; a parameter tells them to go into the rows below.
    pub(crate) fn branch_call(&self, b: &Branch, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let blank = || b.rows.cols.borrow().iter().map(|c| db::default(&c.ty)).collect::<Vec<_>>();
        let deep = |i: usize| given(a, i).map_or(Ok(false), truth);
        let free = |r: &Rc<Obj>| if let Obj::Leaf(l) = &**r { *l.up.borrow_mut() = None };
        Ok(Some(match low {
            "добавить" | "add" => Value::Obj(b.add(blank())),
            "вставить" | "insert" => {
                let i = idx(need(a, 0)?)?;
                if i > b.rows.rows.borrow().len() { return Err("Индекс за границами коллекции строк".into()); }
                Value::Obj(b.put(i, blank()))
            }
            "удалить" | "delete" => { let i = self.row_at(&b.rows, need(a, 0)?)?; free(&b.rows.rows.borrow_mut().remove(i)); Value::Undefined }
            "очистить" | "clear" => { b.rows.rows.borrow_mut().drain(..).for_each(|r| free(&r)); Value::Undefined }
            "сортировать" | "sort" => {
                self.table_method(&b.rows, low, a)?;
                if deep(1)? { for r in b.rows.rows.borrow().iter() { if let Some(b) = under(r) { self.branch_call(b, low, a)?; } } }
                Value::Undefined
            }
            "количество" | "count" | "получить" | "get" | "индекс" | "indexof" | "сдвинуть" | "move" => self.table_method(&b.rows, low, a)?,
            "найтистроки" | "findrows" | "итог" | "total" | "выгрузитьколонку" | "unloadcolumn" => if deep(1)? { self.table_method(&b.all(), low, a)? } else { self.table_method(&b.rows, low, a)? },
            "найти" | "find" | "заполнитьзначения" | "fillvalues" | "загрузитьколонку" | "loadcolumn" => if deep(2)? { self.table_method(&b.all(), low, a)? } else { self.table_method(&b.rows, low, a)? },
            _ => return Ok(None),
        }))
    }
    /// `РезультатЗапроса.Выгрузить()`: a table, or a tree where the rows of a group stand under its total.
    pub(crate) fn unload(&self, r: &Rows, tree: bool) -> Res {
        // what the query knows of a column stays with it, so that an empty table can be asked again; a value of another type may still come in
        let cols: Vec<Col> = r.cols.iter().map(|c| { let s = Sym::new(&c.0); Col { name: s.name, low: s.low, ty: Ty { any: true, num: c.1.num, str: c.1.str, date: c.1.date, boolean: c.1.boolean, refs: c.1.refs.clone(), ..Default::default() } } }).collect();
        // a tabular section among the fields becomes a table, too
        let cells = |i: usize| r.rows[i].iter().map(|v| match v { Value::Obj(o) => match &**o { Obj::Result(x) => self.unload(x, false), _ => Ok(v.clone()) }, v => Ok(v.clone()) }).collect::<Res<Vec<_>>>();
        if !tree {
            let t = Table::default();
            t.cols.borrow_mut().extend(cols);
            for i in 0..r.rows.len() { t.push(cells(i)?); }
            return Ok(Value::obj(Obj::Table(t)));
        }
        fn go(r: &Rows, of: Option<usize>, to: &Obj, cells: &dyn Fn(usize) -> Res<Vec<Value>>) -> Res<()> {
            let Obj::Branch(b) = to else { return Ok(()) };
            for i in r.children(of) { if let Obj::Leaf(l) = &*b.add(cells(i)?) { go(r, Some(i), &l.rows, cells)? } }
            Ok(())
        }
        let t = new_tree(cols);
        if let Obj::Tree(t) = &t { go(r, None, &t.rows, &cells)? }
        Ok(Value::obj(t))
    }
}
