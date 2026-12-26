//! Calculation registers: recalculations, `ПолучитьБазу`, `ПолучитьДанныеГрафика`, `ПолучитьДополнение`.
use crate::db::{self, Sql};
use crate::interp::{struct_put, Exc, Interp, Res};
use crate::lexer::Sym;
use crate::meta::{Field, Kind, MetaObj, Role, Ty};
use crate::objects::*;
use crate::value::{self, Value};
use crate::write::cut;
use std::cell::RefCell;
use std::rc::Rc;

fn given(a: &[Value], i: usize) -> Option<&Value> { a.get(i).filter(|v| !matches!(v, Value::Undefined) && !matches!(v, Value::Sys(x, _) if &**x == "\0omitted")) }
/// `Регистр.Поле, Регистр.Поле`: register in lower case ("" when it is not given) and field.
fn paths(t: &str) -> Vec<(String, String)> {
    t.split(',').map(str::trim).filter(|x| !x.is_empty()).map(|x| x.split_once('.').map_or((String::new(), x.into()), |(r, f)| (r.trim().to_lowercase(), f.trim().into()))).collect()
}
/// The field for a register, if the list names one.
fn of<'a>(list: &'a [(String, String)], reg: &str) -> Option<&'a str> { list.iter().find(|x| x.0 == reg || x.0.is_empty()).map(|x| x.1.as_str()) }

impl Interp {
    // ---- recalculations
    /// Whether records of this register may ask for a recalculation of any.
    pub(crate) fn has_recalcs(&self, reg: usize) -> bool { self.meta(reg).kind == Kind::Calc && self.cfg.objects.iter().any(|o| o.recalc.is_some()) }
    /// Pairs of a chart of calculation types: a type and one that displaces it.
    pub(crate) fn displacing(&self, chart: &MetaObj) -> Res<Vec<(Value, Value)>> {
        let t = chart.tabs.iter().find(|t| t.low == "вытесняющиевидырасчета").ok_or("Нет вытесняющих видов расчёта")?;
        let own = Field { name: "Ссылка".into(), ..t.fields[1].clone() };
        Ok(self.select(&format!("\"{}_{}\"", chart.table(), t.name), &[own, t.fields[1].clone()], &[])?.into_iter().filter_map(|r| { let mut r = r.into_iter(); Some((r.next()?, r.next()?)) }).collect())
    }
    /// Pairs of dates in their order.
    pub(crate) fn periods(&self, tail: &str, f: &[Field], p: &[Sql]) -> Res<Vec<(i64, i64)>> {
        let mut v: Vec<(i64, i64)> = self.select(tail, f, p)?.iter().filter_map(|r| if let [Value::Date(a), Value::Date(b)] = r[..] { Some((a, b)) } else { None }).collect();
        v.sort_unstable();
        Ok(v)
    }
    /// Adds a record of a recalculation; `false`: the same one is there already.
    pub(crate) fn add_recalc(&self, m: &MetaObj, v: &[Value]) -> Res<bool> {
        let p = m.fields.iter().zip(v).map(|(f, v)| db::store(&self.cfg, &f.ty, v)).collect::<Result<Vec<_>, _>>()?;
        let w: Vec<String> = m.fields.iter().enumerate().map(|(i, f)| format!("\"{}\" = ?{}", f.name, i + 1)).collect();
        if !self.db.rows(&format!("SELECT 1 FROM \"{}\" WHERE {} LIMIT 1", m.table(), w.join(" AND ")), &p)?.is_empty() { return Ok(false); }
        self.insert(&m.table(), None, &m.fields, v, None)?;
        Ok(true)
    }
    /// The records of a recorder are new: nothing of them waits for a recalculation.
    pub(crate) fn clear_recalcs(&self, reg: usize, recorder: &[Sql]) -> Res<()> {
        for m in self.cfg.objects.iter().filter(|o| o.recalc.as_ref().is_some_and(|r| r.register == reg)) {
            self.db.lock(&m.table())?;
            self.db.run(&format!("DELETE FROM \"{}\" WHERE \"ОбъектПерерасчета\" = ?1", m.table()), recorder)?;
        }
        Ok(())
    }
    /// Records that have to be calculated again after a set of `reg` has changed. `rows`: its old and its new records, `moved`: records with
    /// another actual period, `me`: the recorder that is written and the number after which its records are new. What is written now does not ask for itself.
    pub(crate) fn recalcs(&self, reg: usize, rows: &[Vec<Value>], moved: &[(Value, Value)], me: Option<(&Value, usize)>) -> Res<()> {
        let from = self.meta(reg);
        let field = |m: &MetaObj, n: &str| m.fields.iter().find(|f| f.name == n).cloned();
        let on = |r: &[Value]| from.field("активность").is_some_and(|i| matches!(r[i], Value::Bool(true)));
        for m in &self.cfg.objects {
            let Some(rc) = &m.recalc else { continue };
            let r = self.meta(rc.register);
            // what a record of the recalculation takes from a record of the register
            let Some(take) = ["Регистратор", "ВидРасчета"].into_iter().chain(rc.dims.iter().map(|d| d.0.as_str())).map(|n| field(r, n)).collect::<Option<Vec<_>>>() else { continue };
            let add = |tail: &str, p: &[Sql]| -> Res<()> {
                let found = self.select(&format!("\"{}\" d WHERE {tail}", r.table()), &take, p)?;
                if found.is_empty() { return Ok(()); }
                self.db.lock(&m.table())?;
                for v in found { self.add_recalc(m, &v)?; }
                Ok(())
            };
            if rc.register == reg {
                let (a, b) = (&take[0].ty, Ty::num(0));
                for (doc, line) in moved {
                    if me.is_some_and(|(x, last)| x.eq(doc) && matches!(line, Value::Num(n) if *n > last.into())) { continue; }
                    add("d.\"Регистратор\" = ?1 AND d.\"НомерСтроки\" = ?2", &[db::store(&self.cfg, a, doc)?, db::store(&self.cfg, &b, line)?])?;
                }
            }
            // leading types are looked for by the base period
            let (Some(chart), Some(kind), true) = (r.chart.map(|c| self.meta(c)), from.field("видрасчета"), r.field("базовыйпериодначало").is_some()) else { continue };
            if rc.dims.iter().any(|d| !d.1.is_empty()) && !rc.dims.iter().any(|d| d.1.iter().any(|l| l.0 == reg)) { continue; }
            let when = if chart.by_action { ["периоддействияначало", "периоддействияконец"] } else { ["периодрегистрации"; 2] }.map(|n| from.field(n));
            let [Some(start), Some(end)] = when else { continue };
            let mut seen = std::collections::HashSet::new();
            for x in rows.iter().filter(|x| on(x)) {
                let key = [kind, start, end].into_iter().chain(rc.dims.iter().flat_map(|d| &d.1).filter(|l| l.0 == reg).filter_map(|l| from.field(&l.1.to_lowercase()))).map(|i| Key::of(&x[i])).collect::<Vec<_>>();
                if !seen.insert(key) { continue; }
                let mut p = vec![db::to_sql(&self.cfg, &x[kind])?, db::to_sql(&self.cfg, &x[start])?, db::to_sql(&self.cfg, &x[end])?];
                let mut w = format!("d.\"Активность\" = TRUE AND d.\"ВидРасчета\" IN (SELECT v.\"Ссылка\" FROM \"{}_ВедущиеВидыРасчета\" v WHERE v.\"ВидРасчета\" = ?1) AND d.\"БазовыйПериодНачало\" <= ?3 AND d.\"БазовыйПериодКонец\" >= ?2", chart.table());
                for (own, lead) in &rc.dims {
                    let Some(f) = field(r, own) else { continue };
                    let mut any = vec![];
                    for (_, n) in lead.iter().filter(|l| l.0 == reg) {
                        let Some(v) = from.field(&n.to_lowercase()).map(|i| &x[i]) else { continue };
                        // a value the dimension cannot hold is equal to none
                        if !db::fit(&f.ty, v).eq(v) { any.push("1 = 0".to_string()); continue; }
                        p.push(db::store(&self.cfg, &f.ty, v)?);
                        any.push(format!("d.\"{own}\" = ?{}", p.len()));
                    }
                    if !any.is_empty() { w += &format!(" AND ({})", any.join(" OR ")); }
                }
                if let Some((doc, last)) = me.filter(|_| rc.register == reg) {
                    p.extend([db::store(&self.cfg, &take[0].ty, doc)?, Sql::Num(last.into())]);
                    w += &format!(" AND NOT (d.\"Регистратор\" = ?{} AND dec_cmp(d.\"НомерСтроки\", ?{}) > 0)", p.len() - 1, p.len());
                }
                add(&w, &p)?;
            }
        }
        Ok(())
    }

    // ---- methods
    /// `ПолучитьДополнение`: records of earlier registration periods whose time the records of the set take, with the three fields of a reversal.
    pub(crate) fn addition(&self, s: &RecordSet) -> Res {
        let m = self.meta(s.meta);
        let at = |n: &str| m.field(n).ok_or_else(|| Exc::from(format!("Регистр «{}» не ведёт периодов действия", m.name)));
        let (start, end, kind, reg, rec, line, back, act) = (at("периоддействияначало")?, at("периоддействияконец")?, at("видрасчета")?, at("периодрегистрации")?, at("регистратор")?, at("номерстроки")?, at("сторно")?, at("активность")?);
        let me = s.filter.borrow().iter().find(|f| f.0 == rec).map(|f| f.1.clone());
        let over = self.displacing(self.meta(m.chart.ok_or("У регистра нет плана видов расчёта")?))?;
        let on = |v: &Value| matches!(v, Value::Bool(true));
        let days = |a: &Value, b: &Value| match (a, b) { (Value::Date(a), Value::Date(b)) => (a.div_euclid(value::DAY) * value::DAY, (b.div_euclid(value::DAY) + 1) * value::DAY), _ => (0, 0) };
        let shown: Vec<usize> = (0..m.fields.len()).filter(|i| *i != rec && *i != line).collect();
        let t = Table::default();
        t.cols.borrow_mut().extend(shown.iter().map(|i| (m.fields[*i].name.clone(), m.fields[*i].ty.clone())).chain(["ПериодРегистрацииСторно", "ПериодДействияНачалоСторно", "ПериодДействияКонецСторно"].map(|n| (n.into(), Ty::date()))).map(|(n, ty)| { let s = Sym::new(&n); Col { name: s.name, low: s.low, ty } }));
        let dims: Vec<usize> = (0..m.fields.len()).filter(|i| m.fields[*i].role == Role::Dim).collect();
        // time already given to a record of this set is not given twice
        let mut free: Vec<((Key, Key), Vec<(i64, i64)>)> = vec![];
        for r in s.rows.borrow().iter() {
            let Obj::Record(r) = &**r else { continue };
            let r = Record { meta: r.meta, tab: None, fields: RefCell::new(r.fields.borrow().clone()), more: Default::default() };
            self.calculation(m, &r)?;
            let n = r.fields.borrow();
            if !on(&n[act]) || on(&n[back]) { continue; }
            let (mut w, mut p) = (String::from("\"Активность\" = TRUE"), vec![]);
            for d in &dims { p.push(db::store(&self.cfg, &m.fields[*d].ty, &n[*d])?); w += &format!(" AND \"{}\" = ?{}", m.fields[*d].name, p.len()); }
            let all: Vec<Vec<Value>> = self.look(&format!("\"{}\" WHERE {w} ORDER BY \"ПериодРегистрации\", \"Регистратор\", \"НомерСтроки\"", m.table()), &m.fields, &p)?.into_iter().filter(|o| !me.as_ref().is_some_and(|x| x.eq(&o[rec]))).collect();
            let date = |v: &Value| if let Value::Date(d) = v { *d } else { 0 };
            let span = days(&n[start], &n[end]);
            for o in all.iter().filter(|o| !on(&o[back]) && date(&o[reg]) < date(&n[reg]) && over.iter().any(|(x, y)| x.eq(&o[kind]) && y.eq(&n[kind]))) {
                let k = (Key::of(&o[rec]), Key::of(&o[line]));
                let i = match free.iter().position(|f| f.0 == k) { Some(i) => i, None => {
                    let p = [db::store(&self.cfg, &m.fields[rec].ty, &o[rec])?, db::store(&self.cfg, &m.fields[line].ty, &o[line])?];
                    let mut v: Vec<(i64, i64)> = self.periods(&format!("\"{}_ФПД\" WHERE \"Регистратор\" = ?1 AND \"НомерСтроки\" = ?2", m.table()), &[m.fields[start].clone(), m.fields[end].clone()], &p)?.into_iter().map(|(a, b)| (a, b + 1)).collect();
                    // reversed before
                    for x in all.iter().filter(|x| on(&x[back]) && x[kind].eq(&o[kind]) && date(&x[reg]) > date(&o[reg])) { v = cut(&v, days(&x[start], &x[end])) }
                    free.push((k, v));
                    free.len() - 1
                } };
                for (a, b) in free[i].1.iter().map(|x| (x.0.max(span.0), x.1.min(span.1))).filter(|x| x.0 < x.1) {
                    t.push(shown.iter().map(|i| o[*i].clone()).chain([n[reg].clone(), Value::Date(a), Value::Date(b - 1)]).collect());
                }
                free[i].1 = cut(&free[i].1, span);
            }
        }
        Ok(Value::obj(Obj::Table(t)))
    }
    /// The condition of a query and its parameters from `Отбор` of a manager's method: a recorder and dimensions.
    fn records_of(&self, m: &MetaObj, v: &Value) -> Res<(String, Vec<(String, Value)>)> {
        let bad = || Exc::from("Отбор должен быть структурой или отбором набора записей");
        let Value::Obj(o) = v else { return Err(bad()) };
        let list: Vec<(String, Value)> = match &**o {
            Obj::Struct(s) => s.borrow().iter().map(|n| (n.low.to_string(), n.value.clone())).collect(),
            Obj::Filter(s) => { let Obj::RecordSet(s) = &**s else { return Err(bad()) }; let f = &self.meta(s.meta).fields; s.filter.borrow().iter().map(|(i, v)| (f[*i].low.clone(), v.clone())).collect() }
            _ => return Err(bad()),
        };
        let (mut w, mut p, mut doc) = (vec![], vec![], false);
        for (i, (n, v)) in list.into_iter().enumerate() {
            let f = m.field(&n).map(|i| &m.fields[i]).filter(|f| f.role == Role::Dim || f.low == "регистратор").ok_or_else(|| Exc::from(format!("Поле отбора «{n}» не обнаружено")))?;
            doc |= f.low == "регистратор";
            w.push(format!("{} = &О{i}", f.name));
            p.push((format!("О{i}"), v));
        }
        if !doc { return Err(format!("Регистр «{}»: в отборе нужен регистратор", m.name).into()); }
        Ok((w.join(" И "), p))
    }
    fn ask(&self, text: &str, p: &[(String, Value)]) -> Res<Vec<Vec<Value>>> {
        let s = RefCell::new(vec![]);
        for (n, v) in p { struct_put(&s, n, v.clone())?; }
        Ok(self.query(text, &Rc::new(Obj::Struct(s)))?.pop().map(|r| r.rows).unwrap_or_default())
    }
    fn table_with(cols: Vec<(String, Ty)>, rows: Vec<Vec<Value>>) -> Value {
        let t = Table::default();
        t.cols.borrow_mut().extend(cols.into_iter().map(|(n, ty)| { let s = Sym::new(&n); Col { name: s.name, low: s.low, ty } }));
        for r in rows { t.push(r); }
        Value::obj(Obj::Table(t))
    }
    /// `ПолучитьБазу` and `ПолучитьДанныеГрафика` of one written record.
    pub(crate) fn of_record(&self, r: &Record, low: &str, a: &[Value]) -> Res {
        let m = self.meta(r.meta);
        let get = |n: &str| m.field(n).map(|i| r.fields.borrow()[i].clone()).unwrap_or(Value::Undefined);
        let (w, p) = (String::from("Регистратор = &О0 И НомерСтроки = &О1"), vec![("О0".to_string(), get("регистратор")), ("О1".into(), get("номерстроки"))]);
        if !matches!(p[0].1, Value::Ref(_, id) if id != [0; 16]) || self.ask(&format!("ВЫБРАТЬ Р.НомерСтроки ИЗ РегистрРасчета.{} КАК Р ГДЕ {w}", m.name), &p)?.is_empty() { return Err(format!("Запись регистра «{}» ещё не записана", m.name).into()); }
        if matches!(low, "получитьбазу" | "getbase") { self.base(m, &w, p, a) } else { self.schedule_rows(m, &w, &p, given(a, 0).ok_or("Недостаточно фактических параметров")?, false) }
    }
    pub(crate) fn schedule_of(&self, m: &MetaObj, filter: &Value, kind: &Value) -> Res { let (w, p) = self.records_of(m, filter)?; self.schedule_rows(m, &w, &p, kind, true) }
    fn schedule_rows(&self, m: &MetaObj, w: &str, p: &[(String, Value)], kind: &Value, numbers: bool) -> Res {
        let what = match kind { Value::Sys(t, v) if &**t == "ВидПериодаРегистраРасчета" => v.clone(), _ => return Err("Нужен ВидПериодаРегистраРасчета".into()) };
        let g = m.schedule.as_ref().ok_or_else(|| Exc::from(format!("У регистра «{}» нет графика", m.name)))?;
        let mut rows = self.ask(&format!("ВЫБРАТЬ Г.НомерСтроки, Г.{}{what} ИЗ РегистрРасчета.{}.ДанныеГрафика({w}) КАК Г УПОРЯДОЧИТЬ ПО Г.НомерСтроки", g.value, m.name), p)?;
        let mut cols = vec![("НомерСтроки".to_string(), Ty::num(0)), (g.value.clone(), Ty::num(10))];
        if !numbers { cols.remove(0); for r in &mut rows { r.remove(0); } }
        Ok(Self::table_with(cols, rows))
    }
    pub(crate) fn base_of(&self, m: &MetaObj, filter: &Value, a: &[Value]) -> Res { let (w, p) = self.records_of(m, filter)?; self.base(m, &w, p, a) }
    /// `a`: `Ресурсы`, `Измерения`, `Разрезы`. A query for each base register, their sums added.
    fn base(&self, m: &MetaObj, w: &str, mut p: Vec<(String, Value)>, a: &[Value]) -> Res {
        let texts = |v: Option<&Value>, what: &str| -> Res<Vec<Vec<(String, String)>>> {
            let Some(v) = v else { return Ok(vec![]) };
            let Value::Obj(o) = v else { return Err(format!("{what}: нужен массив").into()) };
            let Obj::Array(l) = &**o else { return Err(format!("{what}: нужен массив").into()) };
            l.borrow().iter().map(|v| if let Value::Str(s) = v { Ok(paths(s)) } else { Err(format!("{what}: нужен массив строк").into()) }).collect()
        };
        let (sums, cuts) = (texts(given(a, 0), "Ресурсы")?, texts(given(a, 2), "Разрезы")?);
        if sums.is_empty() || sums.iter().any(|s| s.is_empty() || s.iter().any(|x| x.0.is_empty())) { return Err("Ресурсы: нужны имена вида «Регистр.Ресурс»".into()); }
        let dims: Vec<(String, Vec<(String, String)>)> = match given(a, 1) {
            Some(Value::Obj(o)) => match &**o { Obj::Struct(s) => s.borrow().iter().map(|n| Ok((n.name.to_string(), paths(&self.text(&n.value)?)))).collect::<Res<_>>()?, _ => return Err("Измерения: нужна структура".into()) },
            _ => return Err("Измерения: нужна структура".into()),
        };
        let mut regs: Vec<&str> = vec![];
        for (r, _) in sums.iter().flatten() { if !regs.contains(&r.as_str()) { regs.push(r) } }
        let (mut cols, mut rows) = (vec![("НомерСтроки".to_string(), Ty::num(0))], Vec::<Vec<Value>>::new());
        let list = |v: Vec<String>| Value::obj(Obj::Array(RefCell::new(v.iter().map(|s| Value::str(s)).collect())));
        for (k, reg) in regs.iter().enumerate() {
            let b = self.meta(self.cfg.find(Kind::Calc, reg).ok_or_else(|| Exc::from(format!("Регистр расчёта «{reg}» не найден")))?);
            let field = |n: &str| b.field(&n.to_lowercase()).map(|i| &b.fields[i]).ok_or_else(|| Exc::from(format!("У регистра «{}» нет поля «{n}»", b.name)));
            let pairs: Vec<(String, String)> = dims.iter().filter_map(|(d, l)| Some((d.clone(), of(l, reg)?.to_string()))).collect();
            let by: Vec<&Field> = cuts.iter().map(|c| field(of(c, reg).ok_or_else(|| Exc::from(format!("Разрезы: не задано поле регистра «{}»", b.name)))?)).collect::<Res<_>>()?;
            if k == 0 { cols.extend(by.iter().map(|f| (f.name.clone(), f.ty.clone()))) } else { for (c, f) in cols[1..].iter_mut().zip(&by) { c.1 = c.1.clone().merge(f.ty.clone()) } }
            p.truncate(p.iter().take_while(|x| x.0.starts_with('О')).count());
            p.extend([("Свои".into(), list(pairs.iter().map(|x| x.0.clone()).collect())), ("Базовые".into(), list(pairs.iter().map(|x| x.1.clone()).collect())), ("Разрезы".into(), list(by.iter().map(|f| f.name.clone()).collect()))]);
            let mut take = vec!["Б.НомерСтроки".to_string()];
            take.extend(by.iter().map(|f| format!("Б.{}Разрез", f.name)));
            for s in &sums {
                let own = s.iter().filter(|x| x.0 == *reg).map(|x| Ok(format!("Б.{}База", field(&x.1)?.name))).collect::<Res<Vec<_>>>()?;
                take.push(if own.is_empty() { "0".into() } else { own.join(" + ") });
            }
            let take: Vec<String> = take.iter().enumerate().map(|(i, x)| format!("{x} КАК П{i}")).collect();
            for r in self.ask(&format!("ВЫБРАТЬ {} ИЗ РегистрРасчета.{}.База{}(&Свои, &Базовые, &Разрезы, {w}) КАК Б", take.join(", "), m.name, b.name), &p)? {
                let n = 1 + cuts.len();
                match rows.iter_mut().find(|x| x[..n].iter().zip(&r).all(|(a, b)| Key::of(a) == Key::of(b))) {
                    Some(x) => for (x, y) in x[n..].iter_mut().zip(&r[n..]) { if let (Value::Num(a), Value::Num(b)) = (&*x, y) { *x = Value::Num(a.checked_add(*b).ok_or("переполнение суммы")?) } },
                    None => rows.push(r),
                }
            }
        }
        // a record without a base in one register may have it in another
        if !cuts.is_empty() {
            let none = |r: &[Value]| r[1..=cuts.len()].iter().all(|v| matches!(v, Value::Null));
            let full: std::collections::HashSet<Key> = rows.iter().filter(|r| !none(r)).map(|r| Key::of(&r[0])).collect();
            rows.retain(|r| !none(r) || !full.contains(&Key::of(&r[0])));
        }
        let number = |r: &[Value]| if let Value::Num(n) = r[0] { n } else { 0.into() };
        rows.sort_by_key(|r| number(r));
        for s in &sums {
            let (n, mut name, mut i) = (&s[0].1, s[0].1.clone(), 1);
            while cols.iter().any(|c| c.0.to_lowercase() == name.to_lowercase()) { name = format!("{n}{i}"); i += 1; }
            cols.push((name, Ty::num(10)));
        }
        Ok(Self::table_with(cols, rows))
    }
}
