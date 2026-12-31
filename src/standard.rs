//! Standard commands of tables of a form that need more than a line: several rows, sorting, a list on paper; and which commands there are at all.
use crate::form::{form, kind, list_col, What, MANY};
use crate::interp::{Exc, Interp, Res};
use crate::meta::Kind;
use crate::objects::Obj;
use crate::value::Value;
use std::cmp::Ordering;
use std::rc::Rc;

/// Commands the window does itself: what is typed, found or copied is its business.
pub const OF_WINDOW: [&str; 5] = ["find", "cancelsearch", "findbycurrentvalue", "copytoclipboard", "listsettings"];

impl Interp {
    /// Standard commands of a table that work here, in the order of a menu.
    pub fn table_commands(&self, o: &Rc<Obj>, t: usize) -> Vec<&'static str> {
        let bans = form(o).items.borrow()[t].bans.clone();
        let mut all = vec![];
        if let Ok(Some(l)) = self.list_of(o, t) {
            let Obj::List(l) = &*l else { return vec![] };
            let choosing = form(o).choosing.get();
            if choosing { all.push("choose") }
            if let Some(m) = l.table.get() {
                let k = &self.cfg.objects[m];
                if k.kind.stored() {
                    if self.can("insert", m) { all.extend(["create", "copy"]); if k.field("этогруппа").is_some() { all.push("createfolder") } }
                    if self.can("view", m) { all.push("change") }
                    if self.can("update", m) {
                        all.push("setdeletionmark");
                        if k.kind == Kind::Document && !choosing { if self.can("posting", m) { all.push("post") } if self.can("undoposting", m) { all.push("undoposting") } }
                    }
                }
            }
            all.extend(["find", "findbycurrentvalue", "cancelsearch", "sortlistasc", "sortlistdesc", "selectall", "copytoclipboard", "outputlist", "refresh", "listsettings", "dynamicliststandardsettings"]);
        } else {
            let v = { let p = form(o).items.borrow()[t].path.clone(); self.path_value(o, &p) };
            let Ok(Value::Obj(v)) = v else { return vec![] };
            if !matches!(&*v, Obj::RecordSet(_) | Obj::Table(_) | Obj::Choice(_)) { return vec![] }
            if self.editable(o, t) {
                all.extend(["add", "copy", "change", "delete", "moveup", "movedown", "sortlistasc", "sortlistdesc"]);
                if matches!(&*v, Obj::Choice(_)) { all.extend(["checkall", "uncheckall"]) }
                all.push("endedit");
            }
            all.extend(["selectall", "copytoclipboard", "outputlist"]);
        }
        all.retain(|c| !bans.iter().any(|x| x == c || x == "create" && *c == "add"));
        all
    }
    /// A new thing like this one: its form is asked for.
    pub fn copy_of(&self, m: usize, id: [u8; 16]) -> Res<()> { let s = std::cell::RefCell::new(vec![crate::objects::Named { name: "ЗначениеКопирования".into(), low: "значениекопирования".into(), value: Value::Ref(m, id) }]); self.new_object(m, Value::obj(Obj::Struct(s))) }
    pub fn allows(&self, o: &Rc<Obj>, t: usize, command: &str) -> bool { self.table_commands(o, t).contains(&command) }
    /// Whether a button with this command does something here; one that does not is not shown.
    pub fn works(&self, o: &Rc<Obj>, command: &str) -> bool {
        let low = command.to_lowercase();
        let p: Vec<&str> = low.split('.').collect();
        let table = |t: usize, n: &str| self.table_commands(o, t).contains(&match n { "delete" if self.is_list(o, t) => "setdeletionmark", "add" if self.is_list(o, t) => "create", "create" if !self.is_list(o, t) => "add", n => n }) || n == "endedit";
        match p[..] {
            ["form", "standardcommand", n] => {
                let main = self.main_value(o).ok();
                let data = main.as_ref().and_then(|v| if let Value::Obj(x) = v { if let Obj::Data(d) = &**x { Some(self.cfg.objects[d.meta].kind) } else { None } } else { None });
                let list = self.main_list(o);
                match n {
                    "close" | "cancel" | "ok" | "yes" | "no" | "abort" | "retry" | "ignore" => true,
                    // `Записать` of a list is of nothing
                    "write" | "writeandclose" => main.is_some() && !matches!(data, Some(Kind::Report | Kind::Processor)),
                    "postandclose" => data == Some(Kind::Document),
                    "post" | "undoposting" if list.is_none() => data == Some(Kind::Document),
                    "reread" | "copy" | "delete" | "setdeletionmark" | "showinlist" if list.is_none() => data.is_some_and(Kind::stored),
                    "createbasedon" | "generate" => true,
                    // what the form forbids, its table may still have as its own command
                    n => !form(o).items.borrow()[0].bans.iter().any(|x| x == n) && list.is_some_and(|t| table(t, n)),
                }
            }
            ["form", "item", t, "standardcommand", n] => {
                let (k, w) = { let i = form(o).items.borrow(); match i.iter().position(|i| i.low == t && !i.gone) { Some(k) => (k, i[k].what), None => return false } };
                match w { What::Table => table(k, n), What::Other => n == "print" && self.sheet_at(o, k).is_some(), w if matches!(w, What::Input | What::Label) => match n { "clear" => self.editable(o, k), "choose" | "create" => self.editable(o, k) && self.item_field(o, k).is_some_and(|f| !f.0.ty.refs.is_empty()), "open" => self.item_field(o, k).is_some_and(|f| !f.0.ty.refs.is_empty()), _ => false }, _ => false }
            }
            [k, m, "standardcommand", n] => kind(k).and_then(|k| self.cfg.find(k, m)).is_some_and(|m| matches!(n, "createbasedon" | "generate" | "open" | "openlist") || n == "create" && self.can("insert", m)),
            _ => low != "0",
        }
    }
    fn sheet_at(&self, o: &Rc<Obj>, k: usize) -> Option<Rc<Obj>> { let p = form(o).items.borrow()[k].path.clone(); match self.path_value(o, &p) { Ok(Value::Obj(v)) if matches!(&*v, Obj::Sheet(_)) => Some(v), _ => None } }
    /// `Form.Item.Клиент.StandardCommand.Clear`; what needs another page is done by the window.
    pub(crate) fn field_command(&self, o: &Rc<Obj>, k: usize, n: &str, name: &str) -> Res<()> {
        let row = self.table_of(o, k).and_then(|t| form(o).items.borrow()[t].row);
        match n {
            "clear" => self.clear(o, k, row),
            "open" => { let v = self.show_value(o, k, row)?; self.show_ref(&v) }
            "choose" => self.start_choice(o, k).map(|_| ()),
            "print" => { let sheet = self.sheet_at(o, k).ok_or(t!("Печатать нечего"))?; self.asks.borrow_mut().push(crate::form::Ask::Sheet { sheet, title: self.form_title(o), print: true }); Ok(()) }
            _ => Err(t!("Команда «{name}» пока не поддерживается", name).into()),
        }
    }
    /// Shift+F4: `Очистка`, then the field is empty.
    pub fn clear(&self, o: &Rc<Obj>, k: usize, row: Option<usize>) -> Res<()> {
        if !self.editable(o, k) { return Ok(()) }
        if !matches!(self.fire(o, k, "clearing", vec![Self::item_value(o, k), Value::Bool(true)])?[1], Value::Bool(true)) { return Ok(()) }
        let Some((f, _)) = self.item_field(o, k) else { return Ok(()) };
        self.enter(o, k, row, crate::db::default(&f.ty))
    }
    /// `ВыделенныеСтроки`: references of a list, else numbers of rows.
    pub(crate) fn chosen_rows(&self, o: &Rc<Obj>, t: usize, picks: &[usize]) -> Res<Vec<Value>> {
        let n = self.count_rows(o, t)?;
        let Some(l) = self.list_of(o, t)? else { return Ok(picks.iter().filter(|r| **r < n).map(|r| Value::int(*r as i64)).collect()) };
        let Obj::List(l) = &*l else { return Ok(vec![]) };
        let c = list_col(&l.rows.borrow(), "ссылка");
        let mut out = vec![];
        for r in picks.iter().filter(|r| **r < n) { if let (Some(x), Some(c)) = (self.list_row(l, *r)?, c) { out.push(x[c].clone()) } }
        Ok(out)
    }
    /// Puts a mark of deletion on all of these, or takes it off when each has one.
    pub(crate) fn mark_rows(&self, o: &Rc<Obj>, t: usize, picks: &[usize]) -> Res<()> {
        let mut all = vec![];
        for v in self.chosen_rows(o, t, picks)? { all.push(self.call_method(&v, "ПолучитьОбъект", vec![])?) }
        let mut on = false;
        for d in &all { on |= !matches!(self.get(d, "пометкаудаления")?, Value::Bool(true)) }
        for d in &all { self.call_method(d, "УстановитьПометкуУдаления", vec![Value::Bool(on)])?; }
        self.refresh_lists();
        Ok(())
    }
    pub(crate) fn post_rows(&self, o: &Rc<Obj>, t: usize, mode: &str) -> Res<()> {
        let picks = { let i = &form(o).items.borrow()[t]; if i.picks.len() > 1 { i.picks.clone() } else { i.row.into_iter().collect() } };
        for v in self.chosen_rows(o, t, &picks)? {
            let d = self.call_method(&v, "ПолучитьОбъект", vec![])?;
            let mut how = vec![Value::Sys("РежимЗаписиДокумента".into(), mode.into())];
            // one document is posted as by its own button, several keep their dates
            if picks.len() == 1 { how.push(crate::live::by_date()) }
            self.call_method(&d, "Записать", how).map_err(|x| if picks.len() > 1 { Exc::from(format!("{}: {x}", self.text(&v).unwrap_or_default())) } else { x })?;
        }
        self.refresh_lists();
        Ok(())
    }
    /// Takes several rows out at once: one after another they would be numbered again each time.
    pub(crate) fn cut_rows(&self, v: &Value, picks: &[usize]) -> Res<()> {
        let Value::Obj(v) = v else { return Ok(()) };
        let out: std::collections::HashSet<usize> = picks.iter().copied().collect();
        self.rows_as(v, |rows| { let mut k = 0; rows.retain(|_| { k += 1; !out.contains(&(k - 1)) }) })
    }
    /// Changes the rows of a tabular section or of a table; their numbers are put again.
    pub(crate) fn rows_as(&self, v: &Rc<Obj>, f: impl FnOnce(&mut Vec<Rc<Obj>>)) -> Res<()> {
        match &**v {
            Obj::RecordSet(s) => { f(&mut s.rows.borrow_mut()); if s.tab.is_some() { for (n, r) in s.rows.borrow().iter().enumerate() { if let Obj::Record(r) = &**r { self.row_set(r, "номерстроки", Value::int(n as i64 + 1))? } } } }
            Obj::Table(t) | Obj::Choice(t) => f(&mut t.rows.borrow_mut()),
            _ => {}
        }
        Ok(())
    }
    /// The column a person is in, else the first one that holds something.
    pub fn column(&self, o: &Rc<Obj>, t: usize) -> Option<usize> {
        let now = form(o).current.get().filter(|i| self.table_of(o, *i) == Some(t));
        now.or_else(|| self.columns_of(o, t).into_iter().find(|k| !form(o).items.borrow()[*k].path.ends_with(".номерстроки") && !form(o).items.borrow()[*k].path.ends_with(".linenumber")))
    }
    /// Elements of a table that show its data, from the left.
    pub fn columns_of(&self, o: &Rc<Obj>, t: usize) -> Vec<usize> {
        let i = form(o).items.borrow();
        fn go(i: &[crate::form::Item], k: usize, out: &mut Vec<usize>) { for x in i[k].kids.iter().copied().filter(|x| i[*x].visible && !i[*x].gone) { if matches!(i[x].what, What::Columns | What::Group) { go(i, x, out) } else { out.push(x) } } }
        let mut out = vec![];
        go(&i, t, &mut out);
        out
    }
    /// Marks of the rows themselves: a row keeps its own when others are moved or taken out.
    pub fn row_ids(&self, o: &Rc<Obj>, t: usize) -> Vec<usize> {
        let p = form(o).items.borrow()[t].path.clone();
        let of = |r: &Vec<Rc<Obj>>| r.iter().map(|r| Rc::as_ptr(r).cast::<()>() as usize).collect();
        match self.path_value(o, &p) { Ok(Value::Obj(v)) => match &*v { Obj::RecordSet(s) => of(&s.rows.borrow()), Obj::Table(t) | Obj::Choice(t) => of(&t.rows.borrow()), _ => vec![] }, _ => vec![] }
    }
    pub(crate) fn sort_rows(&self, o: &Rc<Obj>, t: usize, down: bool) -> Res<()> {
        let c = self.column(o, t).ok_or(t!("Выберите колонку"))?;
        let (path, table) = { let i = form(o).items.borrow(); (i[c].path.clone(), i[t].path.clone()) };
        let Some(field) = path.strip_prefix(&table).and_then(|x| x.strip_prefix('.')) else { return Ok(()) };
        if let Some(l) = self.list_of(o, t)? {
            let Obj::List(l) = &*l else { return Ok(()) };
            // references go by what is seen, as a person expects
            let by = self.path_field(o, &path).filter(|f| f.0.ty.count() == 1).and_then(|f| f.0.ty.refs.first().copied()).and_then(|m| ["наименование", "дата"].iter().find_map(|n| self.cfg.objects[m].fields.iter().find(|f| f.low == *n))).map(|f| format!(".{}", f.name)).unwrap_or_default();
            crate::aspects::list_sort(l, &format!("{}{by}", crate::meta::std_ru(field).unwrap_or(field)), down);
            l.unordered.set(0);
            l.stale.set(true);
            { let i = &mut form(o).items.borrow_mut()[t]; i.picks.clear(); i.row = i.row.map(|_| 0); }
            self.keep_order(o, t);
            return Ok(())
        }
        let Value::Obj(v) = self.path_value(o, &table)? else { return Ok(()) };
        let mut keys = vec![];
        while let Some(r) = self.nth(&Value::Obj(v.clone()), keys.len())? { keys.push(field.split('.').try_fold(r, |v, p| if matches!(v, Value::Undefined | Value::Null) { Ok(Value::Undefined) } else { self.get(&v, p) })?) }
        let texts = self.texts_of(keys.iter())?;
        let text = |v: &Value| if let Value::Ref(m, id) = v { texts.get(&(*m, *id)).map(|t| t.to_lowercase()).unwrap_or_default() } else { String::new() };
        let mut order: Vec<(usize, String)> = keys.iter().map(text).enumerate().collect();
        order.sort_by(|a, b| { let x = a.1.cmp(&b.1).then_with(|| if a.1.is_empty() { keys[a.0].order(&keys[b.0]) } else { Ordering::Equal }); if down { x.reverse() } else { x } });
        self.rows_as(&v, |rows| *rows = order.iter().map(|x| rows[x.0].clone()).collect())?;
        { let i = &mut form(o).items.borrow_mut()[t]; i.picks.clear(); i.row = i.row.and_then(|r| order.iter().position(|x| x.0 == r)); }
        self.touched(o, &table);
        Ok(())
    }
    /// `Пометка` of all rows of a list of values.
    pub(crate) fn check_all(&self, o: &Rc<Obj>, t: usize, on: bool) -> Res<()> {
        let p = form(o).items.borrow()[t].path.clone();
        let v = self.path_value(o, &p)?;
        let mut n = 0;
        while let Some(r) = self.nth(&v, n)? { self.set(&r, "пометка", Value::Bool(on))?; n += 1 }
        self.touched(o, &p);
        self.fire(o, t, "onchange", vec![Self::item_value(o, t)]).map(|_| ())
    }
    /// Texts of rows as they are seen: headings with whether they are of numbers, and the rows.
    pub fn rows_text(&self, o: &Rc<Obj>, cols: &[usize], rows: &[usize]) -> Vec<Vec<String>> { rows.iter().map(|r| cols.iter().map(|c| self.show_text(o, *c, Some(*r))).collect()).collect() }
    /// The rows of a table on paper.
    pub(crate) fn rows_sheet(&self, o: &Rc<Obj>, t: usize) -> Res<(Rc<Obj>, String)> {
        let n = self.count_rows(o, t)?;
        if n > MANY { return Err(t!("За раз выводится не больше {n} {n|строки|строк|строк}: сделайте отбор", n = MANY).into()) }
        let picks = form(o).items.borrow()[t].picks.clone();
        let rows = if picks.len() > 1 { picks } else { (0..n).collect() };
        let cols = self.columns_of(o, t);
        let head: Vec<(String, bool)> = cols.iter().map(|c| { let p = form(o).items.borrow()[*c].path.clone(); (self.title_of(o, *c), self.path_field(o, &p).is_some_and(|f| f.0.ty.num.is_some())) }).collect();
        let title = { let own = self.title_of(o, t); if self.main_list(o) == Some(t) || own.is_empty() { self.form_title(o) } else { own } };
        let mut lines = self.rows_text(o, &cols, &rows);
        let mut head = head;
        let named: Vec<(String, String)> = cols.iter().zip(&head).map(|(c, h)| (form(o).items.borrow()[*c].path.rsplit('.').next().unwrap_or("").to_lowercase(), h.0.clone())).collect();
        let some = form(o).items.borrow()[t].picks.len() > 1;
        let around = match self.list_around(o, t, &named, &rows, some)? {
            Some((a, calc)) => { if let Some(n) = calc { head.push((n, true)); for (l, r) in lines.iter_mut().zip(&rows) { l.push(self.list_calc(o, t, *r).map_or(String::new(), |x| x.1)) } } a }
            None => Default::default(),
        };
        Ok((crate::feed::paper(&title, &head, lines, &around), title))
    }
}

/// `ИсточникКоманд`: a bar or a group of buttons that takes the commands of the form or of a table is a bar that fills itself.
/// The window has one place for them at the title and one at the table, so only the leave to fill is kept.
pub(crate) fn sources(r: roxmltree::Node, items: &mut [crate::form::Item], attrs: &[crate::form::Attr]) {
    let main = attrs.iter().find(|a| a.main).map(|a| a.low.clone()).unwrap_or_default();
    for n in r.descendants().filter(|n| n.tag_name().name() == "CommandSource") {
        let from = n.text().unwrap_or("").trim();
        if let Some(m) = n.ancestors().find(|a| a.tag_name().name() == "ContextMenu").and_then(|m| m.attribute("name")) { if let Some(i) = items.iter_mut().find(|i| i.name == m) { i.autofill = true } continue }
        let table = from.strip_prefix("Item.").and_then(|t| items.iter().position(|i| i.name == t));
        if from == "Form" || table.is_some_and(|t| !main.is_empty() && items[t].path == main) {
            items[0].autofill = true;
            if let Some(b) = items[0].bar { items[b].autofill = true }
        } else if let Some(t) = table { items[t].autofill = true }
    }
}
impl crate::interp::Interp {
    /// A button of the form does this command of the form already: it is not put beside it once more.
    pub(crate) fn on_form(&self, o: &std::rc::Rc<crate::objects::Obj>, command: &str) -> bool {
        let i = crate::form::form(o).items.borrow();
        i.iter().any(|x| x.what == What::Button && x.command.strip_prefix("Form.StandardCommand.") == Some(command) && {
            let mut k = i.iter().position(|y| std::ptr::eq(x, y)).unwrap_or(0);
            loop { if !i[k].visible || i[k].gone { break false } if k == 0 { break true } k = i[k].parent }
        })
    }
}
