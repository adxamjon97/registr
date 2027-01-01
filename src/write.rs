//! Managers and stored objects: reading, writing, posting, register records, constants, session parameters.
use crate::db::{self, e, Sql};
use crate::interp::{truth, Exc, Interp, Res};
use crate::meta::{Kind, MetaObj, Role, Ty};
use crate::objects::*;
use crate::value::{self, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

fn given(a: &[Value], i: usize) -> Option<&Value> { a.get(i).filter(|v| !matches!(v, Value::Sys(x, _) if &**x == "\0omitted")) }
fn need(a: &[Value], i: usize) -> Res<&Value> { given(a, i).ok_or_else(|| "Недостаточно фактических параметров".into()) }
pub(crate) fn show(m: &MetaObj) -> &str { if m.synonym.is_empty() { &m.name } else { &m.synonym } }
fn refused(m: &MetaObj, a: &[Value], i: usize, act: &str) -> Res<()> { if matches!(a.get(i), Some(Value::Bool(true))) { Err(format!("Не удалось {act}: «{}»", show(m)).into()) } else { Ok(()) } }

/// How records of a set meet those of the base, `РежимЗамещения`: added, instead of all under the filter, or by the key of each record: only those that are there, all, away.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Way { Add, Replace, Update, Merge, Delete }
impl Way {
    fn of(replace: bool) -> Way { if replace { Way::Replace } else { Way::Add } }
    /// What handlers see: Булево, as long as it was enough.
    fn value(self) -> Value { let s = |n: &str| Value::Sys("РежимЗамещения".into(), n.into()); match self { Way::Add => Value::Bool(false), Way::Replace => Value::Bool(true), Way::Update => s("Обновление"), Way::Merge => s("Слияние"), Way::Delete => s("Удаление") } }
}
impl Interp {
    /// What must be in a base from the start: a row for each constant, predefined items, this node of exchange plans. `all`: predefined items, too, that come only when a module asks (`ИнициализироватьПредопределенныеДанные`).
    pub(crate) fn first_rows(&self, all: bool) -> Res<()> {
        for (i, m) in self.cfg.objects.iter().enumerate() {
            let table = m.table();
            match m.kind {
                Kind::Constant => {
                    if !self.db.rows(&format!("SELECT 1 FROM \"{table}\" LIMIT 1"), &[])?.is_empty() { continue; }
                    self.db.lock(&table)?;
                    if self.db.rows(&format!("SELECT 1 FROM \"{table}\" LIMIT 1"), &[])?.is_empty() { self.insert(&table, None, &m.fields, &[db::default(&m.fields[0].ty)], None)? }
                }
                Kind::Catalog | Kind::Chart | Kind::Accounts | Kind::CalcTypes if !m.values.is_empty() && (all || !m.manners.waits) => {
                    let known = |s: &Interp| -> Res<Vec<String>> { Ok(s.db.rows(&format!("SELECT \"ИмяПредопределенныхДанных\" FROM \"{table}\" WHERE \"ИмяПредопределенныхДанных\" <> ''"), &[])?.into_iter().filter_map(|r| if let Some(Sql::Text(t)) = r.into_iter().next() { Some(t) } else { None }).collect()) };
                    if known(self)?.len() >= m.values.len() { continue; }
                    self.db.lock(&table)?;
                    let known = known(self)?;
                    for (v, p) in m.values.iter().zip(&m.predefined).filter(|(v, _)| !known.contains(&v.0)) {
                        // code may take the name off an item: it is there, and an ordinary one from then on
                        if !self.db.rows(&format!("SELECT 1 FROM \"{table}\" WHERE \"Ссылка\" = ?1"), &[db::store(&self.cfg, &m.fields[m.field("ссылка").unwrap_or(0)].ty, &Value::Ref(i, v.2))?])?.is_empty() { continue }
                        let mut f: Vec<Value> = m.fields.iter().map(|f| db::default(&f.ty)).collect();
                        let mut put = |n: &str, v: Value| if let Some(k) = m.field(n) { f[k] = db::fit(&m.fields[k].ty, &v) };
                        put("ссылка", Value::Ref(i, v.2));
                        put("код", Value::str(&p.code));
                        put("наименование", Value::str(&p.title));
                        put("этогруппа", Value::Bool(p.folder));
                        put("имяпредопределенныхданных", Value::str(&v.0));
                        if let Some(x) = p.parent { put("родитель", Value::Ref(i, m.values[x].2)) }
                        if let Some(t) = &p.ty { put("типзначения", Value::obj(Obj::Types(t.clone()))) }
                        if let Some(c) = &p.calc { put("периоддействиябазовый", Value::Bool(c.0)) }
                        if let Some(a) = &p.account { put("вид", Value::int(a.kind)); put("забалансовый", Value::Bool(a.off)); put("порядок", Value::str(if a.order.is_empty() { &p.code } else { &a.order })); for x in &a.flags { put(x, Value::Bool(true)) } }
                        self.insert(&table, None, &m.fields, &f, None)?;
                        if let Some((_, lists)) = &p.calc {
                            for (t, list) in m.tabs.iter().zip(lists) {
                                for (n, x) in list.iter().enumerate() {
                                    let r = x.split_once('.').and_then(|(c, x)| { let c = self.cfg.find(Kind::CalcTypes, c)?; Some(Value::Ref(c, self.meta(c).values.iter().find(|v| v.0.to_lowercase() == x)?.2)) }).ok_or_else(|| format!("Вид расчёта «{}»: не найден «{x}»", v.0))?;
                                    self.insert(&format!("{table}_{}", t.name), None, &t.fields, &[Value::int(n as i64 + 1), r, Value::Bool(true)], Some(&Value::Ref(i, v.2)))?;
                                }
                            }
                        }
                        let (Some(a), Some(t), Some(c)) = (&p.account, m.tabs.first(), m.chart) else { continue };
                        for (n, (kind, turns, flags)) in a.subs.iter().enumerate() {
                            let id = self.meta(c).values.iter().find(|x| x.0.to_lowercase() == *kind).ok_or_else(|| format!("Счёт «{}»: нет вида субконто «{kind}»", v.0))?.2;
                            let row: Vec<Value> = t.fields.iter().map(|f| match f.low.as_str() { "номерстроки" => Value::int(n as i64 + 1), "видсубконто" => Value::Ref(c, id), "предопределенное" => Value::Bool(true), "толькообороты" => Value::Bool(*turns), x => Value::Bool(flags.iter().any(|f| f == x)) }).collect();
                            self.insert(&format!("{table}_{}", t.name), None, &t.fields, &row, Some(&Value::Ref(i, v.2)))?;
                        }
                    }
                }
                Kind::Exchange => if self.this_node(i)?.is_none() {
                    self.db.lock(&table)?;
                    if self.this_node(i)?.is_some() { continue; }
                    let f: Vec<Value> = m.fields.iter().map(|f| match f.low.as_str() { "ссылка" => Value::Ref(i, db::new_ref()), "этотузел" => Value::Bool(true), _ => db::default(&f.ty) }).collect();
                    self.insert(&table, None, &m.fields, &f, None)?;
                },
                _ => {}
            }
        }
        Ok(())
    }
    pub(crate) fn this_node(&self, i: usize) -> Res<Option<Value>> { let m = self.meta(i); Ok(self.select(&format!("\"{}\" WHERE \"ЭтотУзел\" = TRUE", m.table()), &m.fields[..1], &[])?.pop().map(|mut r| r.remove(0))) }
    pub(crate) fn constant(&self, i: usize) -> Res { let m = self.meta(i); Ok(self.select(&format!("\"{}\"", m.table()), &m.fields, &[])?.pop().map_or_else(|| db::default(&m.fields[0].ty), |mut r| r.remove(0))) }

    /// The same with the rights of the user.
    pub(crate) fn constant_seen(&self, i: usize) -> Res { let m = self.meta(i); Ok(self.look(&format!("\"{}\"", m.table()), &m.fields, &[])?.pop().map_or_else(|| db::default(&m.fields[0].ty), |mut r| r.remove(0))) }
    /// For a form of constants: one that the user may not read looks empty, both when it is shown and when it is compared with what was entered.
    pub(crate) fn constant_shown(&self, i: usize) -> Res { if self.can("read", i) { self.constant(i) } else { Ok(db::default(&self.meta(i).fields[0].ty)) } }
    /// The value of a functional option; one that is not read in the privileged mode needs the right to its constant.
    pub(crate) fn option(&self, low: &str, constant: usize) -> Res {
        if !self.limited() || crate::metadata::names(&self.cfg.root.join("FunctionalOptions")).into_iter().find(|n| n.to_lowercase() == low).is_some_and(|n| self.flag("FunctionalOptions", &n, "PrivilegedGetMode")) { self.constant(constant) } else { self.constant_seen(constant) }
    }

    /// A functional option kept in a register or in an attribute: read by the parameters, `ПараметрыФункциональныхОпций`. Where one that matters is not given, the option is off.
    pub(crate) fn option_of(&self, name: &str, params: Option<&Value>) -> Res {
        let place = |v: Option<Value>| match v { Some(Value::Sys(_, p)) => Some(p.to_string()), _ => None };
        let real = crate::metadata::names(&self.cfg.root.join("FunctionalOptions")).into_iter().find(|n| n.to_lowercase() == name.to_lowercase()).unwrap_or_default();
        let Some(at) = place(self.told_get(&format!("ФункциональнаяОпция.{real}"), "хранение")?) else { return Ok(Value::Bool(false)) };
        let p: Vec<&str> = at.split('.').collect();
        let (Some(m), Some(field)) = (self.meta_by_path(&at), p.last()) else { return Ok(Value::Bool(false)) };
        let off = || Ok(self.meta(m).field(&field.to_lowercase()).map_or(Value::Bool(false), |f| crate::db::default(&self.meta(m).fields[f].ty)));
        // what each parameter means here
        let (whole, mut by) = (format!("{}.{}", p[0], p[1]), vec![]);
        for n in crate::metadata::names(&self.cfg.root.join("FunctionalOptionsParameters")) {
            if let Some(Value::Obj(l)) = self.told_get(&format!("ПараметрФункциональныхОпций.{n}"), "использование")? { if let Obj::MetaList(l) = &*l { for x in l { if let Some(d) = x.strip_prefix(&format!("{whole}.")).and_then(|r| r.rsplit('.').next()).map(str::to_string).or_else(|| (*x == whole).then(|| "Ссылка".to_string())) { by.push((d, n.to_lowercase())) } } } }
        }
        if self.meta(m).kind != crate::meta::Kind::Info { by.retain(|b| b.0 == "Ссылка") }
        let (s, mut cond) = (RefCell::new(vec![]), vec![]);
        for (k, (d, n)) in by.iter().enumerate() {
            let Some(v) = params.and_then(|p| self.get(p, n).ok()) else { return off() };
            crate::interp::struct_put(&s, &format!("П{k}"), v)?;
            cond.push(format!("Т.{d} = &П{k}"));
        }
        if cond.is_empty() { return off() }
        let r = self.freely(|| self.query(&format!("ВЫБРАТЬ ПЕРВЫЕ 1 Т.{field} КАК Значение ИЗ {whole} КАК Т ГДЕ {}", cond.join(" И ")), &Rc::new(Obj::Struct(s))))?;
        match r.into_iter().next().and_then(|r| r.rows.into_iter().next()).and_then(|r| r.into_iter().next()) { Some(v) => Ok(v), None => off() }
    }

    // ---- session parameters
    pub(crate) fn session_right(&self, low: &str, right: &str) -> Res<()> { if matches!(*self.grant_named(right, &format!("sessionparameter.{low}")), crate::rights::Grant::No) { Err(format!("{} Параметр сеанса «{low}»", crate::rights::DENIED).into()) } else { Ok(()) } }
    fn session_param(&self, low: &str) -> Res<&(String, String, Ty)> { self.cfg.session.iter().find(|p| p.1 == low).ok_or_else(|| "Параметр сеанса не обнаружен".into()) }
    pub(crate) fn session_get(&self, low: &str) -> Res {
        let p = self.session_param(low)?;
        if !self.session.borrow().contains_key(low) { self.set_session(&p.0)?; }
        self.session.borrow().get(low).cloned().ok_or_else(|| format!("Значение параметра сеанса «{}» не установлено", p.0).into())
    }
    pub(crate) fn session_set(&self, low: &str, v: Value) -> Res<()> {
        let v = db::fit(&self.session_param(low)?.2, &v);
        self.session.borrow_mut().insert(low.into(), v);
        Ok(())
    }

    // ---- managers
    /// A method every manager of this kind has. None: it may be in the module of the manager.
    pub(crate) fn manager(&self, i: usize, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let m = self.meta(i);
        let k = m.kind;
        let new = || -> Res<Rc<Obj>> { let d = self.new_data(i, None)?; self.event(&d, i, "обработказаполнения", &mut vec![Value::Undefined, Value::Undefined, Value::Bool(true)])?; Ok(d) };
        if k == Kind::Exchange { if let Some(v) = self.exchange_call(Some(i), low, a)? { return Ok(Some(v)); } }
        Ok(Some(match low {
            "создатьэлемент" | "createitem" if matches!(k, Kind::Catalog | Kind::Chart) => Value::Obj(new()?),
            "создатьгруппу" | "createfolder" if matches!(k, Kind::Catalog | Kind::Chart) => { let d = Value::Obj(self.new_data(i, None)?); self.set(&d, "этогруппа", Value::Bool(true))?; d }
            "создатьсчет" | "createaccount" if k == Kind::Accounts => Value::Obj(new()?),
            "получитьграницу" | "getbound" if k == Kind::Sequence => {
                let (w, p) = self.of_dims(m, given(a, 0))?;
                let r = self.look(&format!("\"{}_Границы\" WHERE {w} ORDER BY \"Период\", \"Регистратор\" LIMIT 1", m.table()), &m.fields[..2], &p)?.pop();
                match r.as_deref() { Some([Value::Date(d), r]) => Value::obj(Obj::Moment(*d, r.clone())), _ => Value::obj(Obj::Moment(0, Value::Undefined)) }
            }
            "установитьграницу" | "setbound" if k == Kind::Sequence => {
                let at = moment(need(a, 0)?)?;
                self.need("update", i)?;
                let (w, p) = self.of_dims(m, given(a, 1))?;
                self.atomic(|| {
                    for d in self.sequence_dims(m, &w, &p)? { self.set_bound(m, &d, Some(&at))?; }
                    Ok(())
                })?;
                Value::Undefined
            }
            "проверить" | "check" if k == Kind::Sequence => { self.need("read", i)?; Value::Bool(self.stale(m, given(a, 0), given(a, 1))?.is_empty()) }
            "восстановить" | "restore" if k == Kind::Sequence => {
                self.need("update", i)?;
                for r in self.stale(m, given(a, 0), given(a, 1))? {
                    let Value::Ref(k, id) = &r[1] else { continue };
                    let o = self.new_data(*k, Some(*id))?;
                    self.atomic(|| { self.write_data(&o, Some(Value::Sys("РежимЗаписиДокумента".into(), "Проведение".into())), None)?; self.set_bound(m, &r[2..], Some(&r[..2])) })?;
                }
                Value::Undefined
            }
            "создатьвидрасчета" | "createcalculationtype" if k == Kind::CalcTypes => Value::Obj(new()?),
            "создатьдокумент" | "createdocument" if k == Kind::Document => Value::Obj(new()?),
            "создатьузел" | "createnode" if k == Kind::Exchange => Value::Obj(new()?),
            "создатьбизнеспроцесс" | "createbusinessprocess" if k == Kind::Process => Value::Obj(new()?),
            "создатьзадачу" | "createtask" if k == Kind::Task => Value::Obj(new()?),
            "создать" | "create" if matches!(k, Kind::Report | Kind::Processor) => Value::Obj(self.new_data(i, None)?),
            "этотузел" | "thisnode" if k == Kind::Exchange => self.this_node(i)?.unwrap_or(Value::Undefined),
            "количество" | "count" if k == Kind::Enum => Value::int(m.values.len() as i64),
            "индекс" | "indexof" if k == Kind::Enum => match need(a, 0)? {
                Value::Ref(owner, id) if *owner == i => Value::int(m.values.iter().position(|value| value.2 == *id).map_or(-1, |place| place as i64)),
                _ => Value::int(-1),
            },
            "получить" | "get" if k == Kind::Enum => match m.values.get(crate::interp::idx(need(a, 0)?)?) { Some(value) => Value::Ref(i, value.2), None => return Err("Индекс находится за границами перечисления".into()) },
            "пустаяссылка" | "emptyref" if k.has_ref() => Value::Ref(i, [0; 16]),
            "получитьссылку" | "getref" if k.stored() => Value::Ref(i, match given(a, 0) {
                None => db::new_ref(),
                Some(Value::Sys(t, x)) if &**t == "УникальныйИдентификатор" => crate::meta::uuid(x).ok_or("Нужен УникальныйИдентификатор")?,
                _ => return Err("Нужен УникальныйИдентификатор".into()),
            }),
            "получить" | "get" if k == Kind::Constant => self.constant_seen(i)?,
            "установить" | "set" if k == Kind::Constant => { let d = self.new_data(i, None)?; self.set(&Value::Obj(d.clone()), "значение", need(a, 0)?.clone())?; self.write_data(&d, None, None)?; Value::Undefined }
            "создатьменеджерзначения" | "createvaluemanager" if k == Kind::Constant => Value::Obj(self.new_data(i, None)?),
            "выбрать" | "select" if k.stored() || matches!(k, Kind::Accum | Kind::Info) => {
                let (tail, p) = self.selection(m, a)?;
                self.picked(i, m, &tail, &p)?
            }
            "найтипокоду" | "findbycode" | "найтипономеру" | "findbynumber" | "найтипонаименованию" | "findbydescription" | "найтипореквизиту" | "findbyattribute" if k.stored() => {
                let (f, v) = match low { "найтипокоду" | "findbycode" => ("код".into(), need(a, 0)?), "найтипономеру" | "findbynumber" => ("номер".into(), need(a, 0)?), "найтипореквизиту" | "findbyattribute" => (self.text(need(a, 0)?)?.to_lowercase(), need(a, 1)?), _ => ("наименование".into(), need(a, 0)?) };
                let f = &m.fields[m.field(&f).ok_or("Поле не обнаружено")?];
                let mut p = vec![db::store(&self.cfg, &f.ty, &db::fit(&f.ty, v))?];
                let mut w = format!("\"{}\" = ?1", f.name);
                // numbers repeat in every period: the date says which one
                if let ("найтипономеру" | "findbynumber", Some(Value::Date(d)), Some(_)) = (low, given(a, 1), value::trunc(0, m.number_period)) {
                    p.extend([Sql::Int(value::trunc(*d, m.number_period).unwrap_or(0)), Sql::Int(value::next_period(*d, m.number_period).unwrap_or(i64::MAX))]);
                    w += " AND \"Дата\" >= ?2 AND \"Дата\" < ?3";
                }
                self.look(&format!("\"{}\" WHERE {w} LIMIT 1", m.table()), &m.fields[..1], &p)?.into_iter().next().map_or(Value::Ref(i, [0; 16]), |mut r| r.remove(0))
            }
            "создатьменеджерзаписи" | "createrecordmanager" if k == Kind::Info && !m.subordinate => Value::obj(Obj::RecordManager(self.new_record(i, None))),
            "создатьнаборзаписей" | "createrecordset" if k.register() => { let s = self.new_set(i, None); self.born(&s, i)?; Value::Obj(s) }
            "срезпоследних" | "slicelast" | "срезпервых" | "slicefirst" | "получитьпоследнее" | "getlast" | "получитьпервое" | "getfirst" if m.periodic => {
                let last = matches!(low, "срезпоследних" | "slicelast" | "получитьпоследнее" | "getlast");
                let one = matches!(low, "получитьпоследнее" | "getlast" | "получитьпервое" | "getfirst");
                let (cond, p) = self.by_filter(m, given(a, 1))?;
                if let (Some(d), Obj::Struct(s)) = (given(a, 0), &*p) { crate::interp::struct_put(s, "НаДату", d.clone())?; }
                let r = self.query(&format!("ВЫБРАТЬ * ИЗ РегистрСведений.{}.{}({}, {})", m.name, if last { "СрезПоследних" } else { "СрезПервых" }, if given(a, 0).is_some() { "&НаДату" } else { "" }, if cond.is_empty() { "ИСТИНА".into() } else { cond.join(" И ") }), &p)?.pop().unwrap_or_default();
                if one { self.resources(m, r) } else { table_of(r) }
            }
            "выбратьпорегистратору" | "selectbyrecorder" if matches!(k, Kind::Accum | Kind::Info) && m.field("регистратор").is_some() => {
                let f = &m.fields[m.field("регистратор").expect("looked at")];
                let p = [db::store(&self.cfg, &f.ty, &db::fit(&f.ty, need(a, 0)?))?];
                self.picked(i, m, &format!("\"{}\" WHERE \"{}\" = ?1 ORDER BY \"НомерСтроки\"", m.table(), f.name), &p)?
            }
            // a table with the names of the dimensions and of the resources themselves
            "остатки" | "balance" | "обороты" | "turnovers" if k == Kind::Accum => {
                let balance = matches!(low, "остатки" | "balance");
                if balance && !m.balance { return Err(format!("Регистр «{}» хранит только обороты", m.name).into()) }
                let dates = if balance { 1 } else { 2 };
                let (cond, p) = self.by_filter(m, given(a, dates).filter(|v| !matches!(v, Value::Undefined)))?;
                let Obj::Struct(s) = &*p else { unreachable!("a structure of parameters") };
                let mut args = vec![];
                for n in 0..dates { args.push(match given(a, n).filter(|v| !matches!(v, Value::Undefined)) { Some(d) => { crate::interp::struct_put(s, &format!("Дата{n}"), d.clone())?; format!("&Дата{n}") } None => String::new() }) }
                if !balance { args.push(String::new()) }
                args.push(cond.join(" И "));
                let names = |at: usize, role: Role| -> Res<Vec<String>> {
                    let all = || m.fields.iter().filter(|f| f.role == role);
                    let t = given(a, at).map_or(Ok(String::new()), |v| if matches!(v, Value::Undefined) { Ok(String::new()) } else { self.text(v) })?;
                    if t.trim().is_empty() { return Ok(all().map(|f| f.name.to_string()).collect()) }
                    t.split(',').map(|n| all().find(|f| f.name.to_lowercase() == n.trim().to_lowercase()).map(|f| f.name.to_string()).ok_or_else(|| Exc::from(format!("Регистр «{}»: нет поля «{}»", m.name, n.trim())))).collect()
                };
                let (dims, sums) = (names(dates + 1, Role::Dim)?, names(dates + 2, Role::Res)?);
                let end = if balance { "Остаток" } else { "Оборот" };
                let fields = dims.iter().map(|d| format!("Т.{d} КАК {d}")).chain(sums.iter().map(|r| format!("СУММА(Т.{r}{end}) КАК {r}"))).collect::<Vec<_>>().join(", ");
                let by = if dims.is_empty() { String::new() } else { format!(" СГРУППИРОВАТЬ ПО {}", dims.iter().map(|d| format!("Т.{d}")).collect::<Vec<_>>().join(", ")) };
                table_of(self.query(&format!("ВЫБРАТЬ {fields} ИЗ РегистрНакопления.{}.{}({}) КАК Т{by}", m.name, if balance { "Остатки" } else { "Обороты" }, args.join(", ")), &p)?.pop().unwrap_or_default())
            }
            "получитьбазу" | "getbase" if k == Kind::Calc => self.base_of(m, need(a, 0)?, &a[1..])?,
            "получитьданныеграфика" | "getscheduledata" if k == Kind::Calc => self.schedule_of(m, need(a, 0)?, need(a, 1)?)?,
            "пересчитатьитоги" | "recalctotals" if crate::totals::has(m) => { self.need("totalscontrol", i)?; self.atomic(|| { self.db.lock(&m.table())?; Ok(db::totals(&self.db, m, true)?) })?; Value::Undefined }
            "получить" | "get" if k == Kind::Info => {
                let (at, filter) = if m.periodic { (given(a, 0), given(a, 1)) } else { (None, given(a, 0)) };
                let (mut cond, p) = self.by_filter(m, filter)?;
                if let (Some(d), Obj::Struct(s)) = (at, &*p) { cond.push("Р.Период = &НаДату".into()); crate::interp::struct_put(s, "НаДату", d.clone())?; }
                let r = self.query(&format!("ВЫБРАТЬ * ИЗ РегистрСведений.{} КАК Р{}", m.name, if cond.is_empty() { String::new() } else { format!(" ГДЕ {}", cond.join(" И ")) }), &p)?.pop().unwrap_or_default();
                self.resources(m, r)
            }
            _ => return Ok(None),
        }))
    }
    fn picked(&self, of: usize, m: &MetaObj, tail: &str, p: &[Sql]) -> Res {
        self.before_read(tail)?;
        let rows = self.look(tail, &m.fields, p)?;
        let list = (0..rows.len()).collect();
        Ok(Value::obj(Obj::Selection { rows: Rc::new(Rows { cols: m.fields.iter().map(|f| (f.name.clone(), f.ty.clone())).collect(), rows, of: Some(of), ..Default::default() }), list, at: Default::default() }))
    }
    /// What `Выбрать` of a manager takes: `([Родитель], [Владелец])` or `([ДатаНачала], [ДатаОкончания])`, then `([Отбор], [Порядок])`.
    fn selection(&self, m: &MetaObj, a: &[Value]) -> Res<(String, Vec<Sql>)> {
        let some = |n: usize| given(a, n).filter(|v| !matches!(v, Value::Undefined));
        let (mut w, mut p) = (vec!["1=1".to_string()], vec![]);
        let mut add = |k: usize, op: &str, v: &Value| -> Res<()> { let f = &m.fields[k]; p.push(db::store(&self.cfg, &f.ty, &db::fit(&f.ty, v))?); w.push(format!("\"{}\" {op} ?{}", f.name, p.len())); Ok(()) };
        let register = m.kind.register();
        let dated = matches!(m.kind, Kind::Document | Kind::Process | Kind::Task) || register && m.field("период").is_some();
        let first = if dated {
            for (n, op) in [(0, ">="), (1, "<=")] {
                match (some(n), m.field(if register { "период" } else { "дата" })) { (None, _) => {} (Some(d @ Value::Date(_)), Some(k)) => add(k, op, d)?, _ => return Err("Границы выборки должны быть датами".into()) }
            }
            2
        } else {
            let names: &[&str] = match m.kind { Kind::Catalog => &["родитель", "владелец"], Kind::Chart | Kind::Accounts => &["родитель"], _ => &[] };
            for (n, name) in names.iter().enumerate() {
                let Some(v) = some(n) else { continue };
                let k = m.field(name).ok_or_else(|| Exc::from(format!("«{}»: нет поля «{}»", m.name, if n == 0 { "Родитель" } else { "Владелец" })))?;
                match v { Value::Ref(r, _) if m.fields[k].ty.refs.contains(r) => add(k, "=", v)?, _ => return Err(format!("«{}»: неверный тип значения «{}»", m.name, m.fields[k].name).into()) }
            }
            names.len()
        };
        if let Some(v) = some(first) {
            let Value::Obj(o) = v else { return Err("Отбор должен быть структурой".into()) };
            let Obj::Struct(s) = &**o else { return Err("Отбор должен быть структурой".into()) };
            for n in s.borrow().iter() { add(crate::meta::place(&m.fields, &n.low).ok_or_else(|| Exc::from(format!("Поле отбора «{}» не обнаружено", n.name)))?, "=", &n.value)?; }
        }
        let mut order = if register {
            // without a period: by the dimensions
            let v: Vec<String> = m.fields.iter().filter(|f| f.role == Role::Dim || matches!(&*f.name, "Период")).map(|f| format!("\"{}\"", f.name)).collect();
            if v.is_empty() { "1".into() } else { v.join(", ") }
        } else { format!("\"{}\"", if matches!(m.kind, Kind::Document | Kind::Process) { "Дата" } else if m.kind == Kind::Accounts { "Порядок" } else { "Наименование" }) };
        if let Some(v) = some(first + 1) {
            let t = self.text(v)?;
            let mut x = t.split_whitespace();
            let n = x.next().ok_or("Не задан порядок выборки")?;
            let f = &m.fields[crate::meta::place(&m.fields, &n.to_lowercase()).ok_or_else(|| Exc::from(format!("Поле порядка «{n}» не обнаружено")))?];
            order = format!("\"{}\"", f.name) + match x.next().map(str::to_lowercase).as_deref() { None | Some("возр" | "asc") => "", Some("убыв" | "desc") => " DESC", _ => return Err("Неверный порядок выборки".into()) };
        }
        Ok((format!("\"{}\" WHERE {} ORDER BY {order}", m.table(), w.join(" AND ")), p))
    }
    /// Conditions of a query and its parameters from `Новый Структура("Измерение", …)`.
    fn by_filter(&self, m: &MetaObj, f: Option<&Value>) -> Res<(Vec<String>, Rc<Obj>)> {
        let p = RefCell::new(vec![]);
        let mut c = vec![];
        if let Some(Value::Obj(o)) = f {
            let Obj::Struct(s) = &**o else { return Err("Отбор должен быть структурой".into()) };
            for (i, n) in s.borrow().iter().enumerate() {
                let f = m.field(&n.low).filter(|f| m.fields[*f].role == Role::Dim).ok_or_else(|| Exc::from(format!("Нет измерения «{}»", n.name)))?;
                c.push(format!("{} = &П{i}", m.fields[f].name));
                crate::interp::struct_put(&p, &format!("П{i}"), n.value.clone())?;
            }
        }
        Ok((c, Rc::new(Obj::Struct(p))))
    }
    /// Resources and attributes of the first row, or empty ones.
    fn resources(&self, m: &MetaObj, r: Rows) -> Value {
        let s = RefCell::new(vec![]);
        for f in m.fields.iter().filter(|f| matches!(f.role, Role::Res | Role::Attr)) {
            let v = r.cols.iter().position(|c| c.0 == f.name).and_then(|c| Some(r.rows.first()?[c].clone())).unwrap_or_else(|| db::default(&f.ty));
            let _ = crate::interp::struct_put(&s, &f.name, v);
        }
        Value::obj(Obj::Struct(s))
    }

    // ---- objects
    /// Whether the base would keep both values the same way.
    pub(crate) fn alike(&self, ty: &crate::meta::Ty, a: &Value, b: &Value) -> bool { a.eq(b) || matches!((db::store(&self.cfg, ty, &db::fit(ty, a)), db::store(&self.cfg, ty, &db::fit(ty, b))), (Ok(x), Ok(y)) if x == y) }
    pub(crate) fn object_method(&self, o: &Rc<Obj>, d: &Data, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let m = self.meta(d.meta);
        let stored = m.kind.stored();
        Ok(Some(match low {
            "записать" | "write" if stored || m.kind == Kind::Constant => { self.write_data(o, given(a, 0).cloned(), given(a, 1).cloned())?; Value::Undefined }
            "установитьссылкунового" | "setnewobjectref" if stored => {
                if !d.is_new.get() { return Err("Ссылку можно задать только новому объекту".into()); }
                match need(a, 0)? { Value::Ref(k, id) if *k == d.meta => d.id.set(*id), _ => return Err("Нужна ссылка на объект этого же вида".into()) }
                Value::Undefined
            }
            "получитьссылкунового" | "getnewobjectref" if stored => Value::Ref(d.meta, if d.is_new.get() { d.id.get() } else { [0; 16] }),
            "этоновый" | "isnew" if stored => Value::Bool(d.is_new.get()),
            "заблокировать" | "lock" => { if stored { self.hold_object(d)? } Value::Undefined }
            "разблокировать" | "unlock" => { self.free_object(d)?; Value::Undefined }
            "заблокирован" | "islocked" => Value::Bool(d.held.borrow().is_some()),
            "модифицированность" | "modified" => {
                let Obj::Data(n) = &*self.bare_data(d.meta, if d.is_new.get() { None } else { Some(d.id.get()) })? else { return Ok(None) };
                let differs = |f: &[crate::meta::Field], a: &[Value], b: &[Value]| f.iter().zip(a).zip(b).any(|((f, a), b)| f.low != "ссылка" && !self.alike(&f.ty, a, b));
                let rows = |x: &Rc<Obj>| -> Vec<Vec<Value>> { let Obj::RecordSet(s) = &**x else { return vec![] }; s.rows.borrow().iter().filter_map(|r| if let Obj::Record(r) = &**r { Some(r.fields.borrow().clone()) } else { None }).collect() };
                Value::Bool(differs(&m.fields, &d.fields.borrow(), &n.fields.borrow()) || m.tabs.iter().zip(d.tabs.iter().zip(&n.tabs)).any(|(t, (x, y))| { let (x, y) = (rows(x), rows(y)); x.len() != y.len() || x.iter().zip(&y).any(|(x, y)| differs(&t.fields, x, y)) }))
            }
            "метаданные" | "metadata" => self.meta_value(d.meta),
            "прочитать" | "read" if m.kind == Kind::Constant => { d.fields.borrow_mut()[0] = self.constant_seen(d.meta)?; Value::Undefined }
            "прочитать" | "read" if stored => {
                if d.is_new.get() { return Err("Объект ещё не записан".into()); }
                let Obj::Data(n) = &*self.bare_data(d.meta, Some(d.id.get()))? else { return Ok(None) };
                *d.fields.borrow_mut() = n.fields.borrow().clone();
                d.version.set(n.version.get());
                let kept = d.base.borrow().is_some();
                for (x, y) in d.tabs.iter().zip(&n.tabs) { if let (Obj::RecordSet(x), Obj::RecordSet(y)) = (&**x, &**y) { *x.rows.borrow_mut() = y.rows.borrow().clone(); } }
                if kept { self.remember(&Value::Obj(o.clone())) }
                Value::Undefined
            }
            "удалить" | "delete" if stored => { self.delete(o, d)?; Value::Undefined }
            "установитьпометкуудаления" | "setdeletionmark" if stored => {
                let on = truth(need(a, 0)?)?;
                self.set(&Value::Obj(o.clone()), "пометкаудаления", Value::Bool(on))?;
                // a marked document has no records
                let posted = m.field("проведен").is_some_and(|i| matches!(d.fields.borrow()[i], Value::Bool(true)));
                let mode = (m.kind == Kind::Document && on && posted).then(|| Value::Sys("РежимЗаписиДокумента".into(), "ОтменаПроведения".into()));
                self.write_data(o, mode, None)?;
                Value::Undefined
            }
            "проверитьзаполнение" | "checkfilling" => Value::Bool(self.check_filling(o, d)?),
            "заполнить" | "fill" => { self.first_values(o, d.meta, given(a, 0).cloned().unwrap_or(Value::Undefined), Value::Undefined)?; Value::Undefined }
            "скопировать" | "copy" if stored => {
                let n = self.new_data(d.meta, None)?;
                if let Obj::Data(x) = &*n {
                    *x.fields.borrow_mut() = d.fields.borrow().clone();
                    for f in ["ссылка", "код", "номер", "дата", "проведен", "пометкаудаления", "имяпредопределенныхданных"] { if let Some(i) = m.field(f) { x.fields.borrow_mut()[i] = db::default(&m.fields[i].ty); } }
                    for (from, to) in d.tabs.iter().zip(&x.tabs) {
                        let (Obj::RecordSet(from), Obj::RecordSet(to)) = (&**from, &**to) else { continue };
                        for r in from.rows.borrow().iter() { if let Obj::Record(r) = &**r { to.rows.borrow_mut().push(Rc::new(Obj::Record(Record { meta: r.meta, tab: r.tab, fields: RefCell::new(r.fields.borrow().clone()), more: Default::default() }))) } }
                    }
                }
                self.event(&n, d.meta, "прикопировании", &mut vec![Value::Obj(o.clone())])?;
                Value::Obj(n)
            }
            "установитьновыйномер" | "setnewnumber" | "установитьновыйкод" | "setnewcode" if stored => { let i = m.field("номер").or(m.field("код")).ok_or("Нет номера или кода")?; d.fields.borrow_mut()[i] = db::default(&m.fields[i].ty); self.atomic(|| self.number(o, d, m, given(a, 0)))?; Value::Undefined }
            "выполнитьзадачу" | "executetask" if m.kind == Kind::Task => { self.execute_task(o, d)?; Value::Undefined }
            "проверитьвыполнение" | "checkexecution" if m.kind == Kind::Task => Value::Bool(self.task_done(o, d)?),
            "получитькартумаршрута" | "getroutemap" if m.kind == Kind::Process => self.route_map(d.meta, (!d.is_new.get()).then(|| d.id.get()).as_ref())?,
            "старт" | "start" if m.kind == Kind::Process => { self.start_process(o, d, given(a, 0))?; Value::Undefined }
            _ => return Ok(None),
        }))
    }
    /// `ПроверитьЗаполнение`: says what is empty. The module may take fields off the list.
    fn check_filling(&self, o: &Rc<Obj>, d: &Data) -> Res<bool> {
        let m = self.meta(d.meta);
        // a folder has only the fields that the platform makes itself
        let folder = m.field("этогруппа").is_some_and(|k| matches!(d.fields.borrow()[k], Value::Bool(true)));
        let list: Vec<Value> = m.fields.iter().filter(|f| f.required && (!folder || f.role == crate::meta::Role::Std)).map(|f| f.name.clone()).chain(m.tabs.iter().filter(|t| t.required && !folder).map(|t| t.name.clone()))
            .chain(m.tabs.iter().filter(|_| !folder).flat_map(|t| t.fields.iter().filter(|f| f.required).map(move |f| format!("{}.{}", t.name, f.name)))).map(|s| Value::str(&s)).collect();
        let list = Rc::new(Obj::Array(RefCell::new(list)));
        let mut a = vec![Value::Bool(false), Value::Obj(list.clone())];
        self.event(o, d.meta, "обработкапроверкизаполнения", &mut a)?;
        let mut ok = !matches!(a[0], Value::Bool(true));
        let mut say = |t: String, field: String| { self.say(t.clone(), Some(Mark { text: t, field, path: String::new() })); ok = false };
        let empty = |v: &Value| match v { Value::Undefined | Value::Null => true, Value::Str(s) => s.trim().is_empty(), Value::Num(n) => n.is_zero(), Value::Date(d) => *d == 0, Value::Ref(_, i) => *i == [0; 16], _ => false };
        let Obj::Array(names) = &*list else { return Ok(ok) };
        for n in names.borrow().iter() {
            let n = self.text(n)?;
            let low = n.to_lowercase();
            if let Some((t, f)) = low.split_once('.') {
                let Some(t) = m.tabs.iter().position(|x| x.low == t) else { continue };
                let (Some(k), Obj::RecordSet(s)) = (m.tabs[t].fields.iter().position(|x| x.low == f), &*d.tabs[t]) else { continue };
                for (i, r) in s.rows.borrow().iter().enumerate() { if let Obj::Record(r) = &**r { if empty(&r.fields.borrow()[k]) { say(t!("Не заполнена колонка «{column}» в строке {n} списка «{table}»", column = m.tabs[t].fields[k].label(), n = i + 1, table = m.tabs[t].label()), format!("{}[{i}].{}", m.tabs[t].name, m.tabs[t].fields[k].name)) } } }
            } else if let Some(t) = m.tabs.iter().position(|x| x.low == low) {
                if matches!(&*d.tabs[t], Obj::RecordSet(s) if s.rows.borrow().is_empty()) { say(t!("Не введено ни одной строки в список «{table}»", table = m.tabs[t].label()), m.tabs[t].name.clone()) }
            } else if let Some(k) = m.field(&low) { if empty(&d.fields.borrow()[k]) { say(t!("Поле «{label}» не заполнено", label = m.fields[k].label()), m.fields[k].name.clone()) } }
        }
        Ok(ok)
    }

    // ---- writing
    /// All or nothing: an error takes back what the closure wrote.
    /// The transaction of a write is one for the modules, too: what a handler begins and ends stands inside of it.
    pub(crate) fn atomic(&self, f: impl FnOnce() -> Res<()>) -> Res<()> {
        if self.db.in_tx() { return self.db.atomic(f) }
        self.db.atomic(|| {
            self.trans.set((1, false));
            let r = f();
            let (n, bad) = self.trans.replace((0, false));
            r?;
            if bad { return Err("В данной транзакции уже происходили ошибки".into()) }
            if n > 1 { return Err("Транзакция, начатая в обработчике, осталась незавершённой".into()) }
            Ok(())
        })
    }
    /// The handler in the module of the object, then subscriptions to the event.
    pub(crate) fn event(&self, o: &Rc<Obj>, meta: usize, name: &str, args: &mut Vec<Value>) -> Res<()> {
        if let Some(m) = self.meta_module(meta, false)? {
            self.born(o, meta)?;
            if let Some(f) = m.method(name).or_else(|| m.method(crate::meta::event_en(name))) {
                let mut a = args[..args.len().min(f.params.len())].to_vec();
                // a handler may name more parameters than this kind of objects gives
                for p in &f.params[a.len()..] { if p.default.is_some() { break } a.push(Value::Undefined) }
                self.call_module(m.clone(), &f.name.low, &mut a, Some(o.clone()))?;
                a.truncate(args.len());
                args.splice(..a.len(), a);
            }
        }
        for s in self.cfg.subscriptions.iter().filter(|s| s.event == name && s.sources.contains(&meta)) {
            let mut a = vec![Value::Obj(o.clone())];
            a.extend(args.iter().cloned());
            a.truncate(self.params_of(&s.handler)?);
            // a handler for sources of several kinds may ask for more than this kind has
            let own = a.len();
            for _ in own..self.must_of(&s.handler)? { a.push(Value::Undefined) }
            self.call_handler(&s.handler, &mut a)?;
            a.truncate(own);
            let n = a.len().max(1) - 1;
            args.splice(..n, a.drain(a.len().min(1)..));
        }
        Ok(())
    }
    pub(crate) fn write_data(&self, o: &Rc<Obj>, mode: Option<Value>, post: Option<Value>) -> Res<()> {
        let Obj::Data(d) = &**o else { return Ok(()) };
        let (was_new, id) = (d.is_new.get(), d.id.get());
        let old = d.fields.borrow().clone();
        let version = d.version.get();
        // it may be a functional option
        if self.meta(d.meta).kind == Kind::Constant { self.access.fits.borrow_mut().clear() }
        let r = self.atomic(|| if self.meta(d.meta).kind == Kind::Constant { self.write_constant(o, d) } else {
            let event = match &mode { Some(Value::Sys(_, v)) if &**v == "Проведение" => "_$Data$_.Post", Some(Value::Sys(_, v)) if &**v == "ОтменаПроведения" => "_$Data$_.Unpost", _ => "" };
            self.write_steps(o, d, mode, post)?;
            self.journal_data(d, if was_new { "_$Data$_.New" } else { "_$Data$_.Update" });
            if !event.is_empty() { self.journal_data(d, event) }
            Ok(())
        });
        if r.is_err() {
            // the object in memory is as before, too
            d.is_new.set(was_new);
            if was_new { d.id.set(id); }
            d.version.set(version);
            *d.fields.borrow_mut() = old;
        } else if d.base.borrow().is_some() { self.remember(&Value::Obj(o.clone())) }
        d.sets.borrow_mut().clear();
        r
    }
    fn write_constant(&self, o: &Rc<Obj>, d: &Data) -> Res<()> {
        let m = self.meta(d.meta);
        let mut a = vec![Value::Bool(false)];
        self.event(o, d.meta, "передзаписью", &mut a)?;
        refused(m, &a, 0, "записать")?;
        self.need("update", d.meta)?;
        self.check_rows("update", d.meta, "1=1", &[])?;
        self.db.run(&format!("UPDATE \"{}\" SET \"Значение\" = ?1", m.table()), &[db::store(&self.cfg, &m.fields[0].ty, &d.fields.borrow()[0])?])?;
        self.check_rows("update", d.meta, "1=1", &[])?;
        self.auto_register(d.meta, &[vec![]], &d.exchange)?;
        let mut a = vec![Value::Bool(false)];
        self.event(o, d.meta, "призаписи", &mut a)?;
        refused(m, &a, 0, "записать")?;
        self.journal_data(d, "_$Data$_.Update");
        Ok(())
    }
    fn write_steps(&self, o: &Rc<Obj>, d: &Data, mode: Option<Value>, post: Option<Value>) -> Res<()> {
        let m = self.meta(d.meta);
        let doc = m.kind == Kind::Document;
        let what = match &mode { Some(Value::Sys(_, v)) => v.to_string(), None => "Запись".into(), _ => return Err("Неверный режим записи".into()) };
        if what == "Проведение" && matches!(self.get(&Value::Obj(o.clone()), "пометкаудаления")?, Value::Bool(true)) { return Err("Помеченный на удаление документ не может быть проведен".into()); }
        let post = if doc && what == "Проведение" { self.how_to_post(d, m, post)? } else { Value::Sys("РежимПроведенияДокумента".into(), "Неоперативный".into()) };
        let wm = Value::Sys("РежимЗаписиДокумента".into(), what.as_str().into());
        let mut a = if doc { vec![Value::Bool(false), wm, post.clone()] } else { vec![Value::Bool(false)] };
        self.event(o, d.meta, "передзаписью", &mut a)?;
        refused(m, &a, 0, "записать")?;
        if doc && what == "Проведение" { self.may_live(d, m, &post)? }
        if d.is_new.get() {
            if d.id.get() == [0; 16] { d.id.set(db::new_ref()) } else {
                // given by `УстановитьСсылкуНового`: it may be locked, or taken already
                self.db.lock(&format!("{}:{}", m.table(), value::hex(&db::ref_blob(&self.cfg, d.meta, &d.id.get()))))?;
                if self.read(d.meta, &d.id.get())?.is_some() { return Err(format!("Объект с такой ссылкой уже записан: «{}»", show(m)).into()); }
            }
        }
        let me = Value::Ref(d.meta, d.id.get());
        self.number(o, d, m, None)?;
        if let (Kind::Accounts, Some(k), Some(c)) = (m.kind, m.field("порядок"), m.field("код")) { let mut f = d.fields.borrow_mut(); if matches!(&f[k], Value::Str(s) if s.is_empty()) { f[k] = f[c].clone() } }
        {
            let mut f = d.fields.borrow_mut();
            f[0] = me.clone();
            if doc && what != "Запись" { let i = m.field("проведен").ok_or("нет поля Проведен")?; f[i] = Value::Bool(what == "Проведение"); }
        }
        self.check_unique(d, m)?;
        self.check_level(d, m)?;
        let blob = [Sql::Blob(db::ref_blob(&self.cfg, d.meta, &d.id.get()))];
        // the right to change needs the row as it was, too; one that others have deleted is a new one
        let right = if !self.limited() || d.is_new.get() || self.read(d.meta, &d.id.get())?.is_none() { "insert" } else { self.check_rows("update", d.meta, "\"Ссылка\" = ?1", &blob)?; "update" };
        self.need(right, d.meta)?;
        if doc && what != "Запись" { self.need(if what == "Проведение" { "posting" } else { "undoposting" }, d.meta)?; }
        self.turn(d, m, &blob[0])?;
        self.insert(&m.table(), Some("Ссылка"), &m.fields, &d.fields.borrow(), None)?;
        for (t, s) in m.tabs.iter().zip(&d.tabs) {
            let Obj::RecordSet(s) = &**s else { continue };
            let name = format!("{}_{}", m.table(), t.name);
            if !d.is_new.get() { self.db.run(&format!("DELETE FROM \"{name}\" WHERE \"Ссылка\" = ?1"), &blob)?; }
            for (i, r) in s.rows.borrow().iter().enumerate() {
                let Obj::Record(r) = &**r else { continue };
                self.row_set(r, "номерстроки", Value::int(i as i64 + 1))?;
                self.insert(&name, None, &t.fields, &r.fields.borrow(), Some(&me))?;
            }
        }
        self.check_rows(right, d.meta, "\"Ссылка\" = ?1", &blob)?;
        if d.is_new.get() { d.version.set(self.version(d.meta, &d.id.get())?.map(|v| [v, v])) }
        d.is_new.set(false);
        self.auto_register(d.meta, &[vec![me.clone()]], &d.exchange)?;
        let mut a = vec![Value::Bool(false)];
        self.event(o, d.meta, "призаписи", &mut a)?;
        refused(m, &a, 0, "записать")?;
        if !doc || what == "Запись" { return Ok(()); }
        let on = what == "Проведение";
        self.freely_if(self.object_flag(m, if on { "PostInPrivilegedMode" } else { "UnpostInPrivilegedMode" }), || self.post_steps(o, d, m, &blob, on, post))
    }
    /// The row gets another version, if it is still the one this object was read from.
    fn turn(&self, d: &Data, m: &MetaObj, id: &Sql) -> Res<()> {
        if d.is_new.get() { return Ok(()) }
        self.not_held((d.meta, d.id.get()))?;
        let mut b = [0; 8];
        db::random(&mut b).map_err(|x| x.to_string())?;
        let new = i64::from_le_bytes(b) | 1;
        let (c, by) = (db::VERSION, db::AUTHOR);
        let me = Sql::Text(format!("{}\t{}\t{}", crate::sessions::here(), crate::sessions::computer(), self.user_name()));
        let Some(old) = d.version.get() else {
            // it came from another base: whatever is here gives way to it, and those who have read that will know
            self.db.run(&format!("UPDATE \"{}\" SET \"{c}\" = ?1, \"{by}\" = ?3 WHERE \"Ссылка\" = ?2", m.table()), &[Sql::Int(new), id.clone(), me])?;
            d.version.set(Some([new, new]));
            return Ok(())
        };
        let n = self.db.run(&format!("UPDATE \"{}\" SET \"{c}\" = ?1, \"{by}\" = ?5 WHERE \"Ссылка\" = ?2 AND \"{c}\" IN (?3, ?4)", m.table()), &[Sql::Int(new), id.clone(), Sql::Int(old[0]), Sql::Int(old[1]), me])?;
        if n == 0 { return Err(format!("{}: объект изменён или удалён после того, как его открыли. Откройте его заново и повторите изменения", show(m)).into()) }
        // while a transaction of the module is open, the state before it may come back
        d.version.set(Some([new, if self.trans.get().0 > 0 { old[1] } else { new }]));
        Ok(())
    }
    fn post_steps(&self, o: &Rc<Obj>, d: &Data, m: &MetaObj, blob: &[Sql], on: bool, post: Value) -> Res<()> {
        // posting starts without the old records of the document, unless its module wants to see them
        if !m.manners.keeps_records && !(on && m.manners.sees_records) { self.drop_records(m, blob, on)?; }
        self.sequences(d, m, on)?;
        d.sets.borrow_mut().clear();
        let mut a = vec![Value::Bool(false), post];
        if on {
            self.event(o, d.meta, "обработкапроведения", &mut a)?;
            refused(m, &a, 0, "провести")?;
            self.write_sets(d)
        } else {
            a.truncate(1);
            self.event(o, d.meta, "обработкаудаленияпроведения", &mut a)?;
            refused(m, &a, 0, "отменить проведение")
        }
    }
    fn drop_records(&self, m: &MetaObj, me: &[Sql], post: bool) -> Res<()> {
        for r in self.lock_records(m, me, post)? {
            let t = self.meta(r).table();
            if self.limited() && !self.db.rows(&format!("SELECT 1 FROM \"{t}\" WHERE \"Регистратор\" = ?1 LIMIT 1"), me)?.is_empty() { self.need("update", r)?; self.check_rows("update", r, "\"Регистратор\" = ?1", me)?; }
            let keys = self.calc_keys(r, "\"Регистратор\" = ?1", me)?;
            let old = if self.has_recalcs(r) { self.select(&format!("\"{t}\" WHERE \"Регистратор\" = ?1"), &self.meta(r).fields, me)? } else { vec![] };
            if crate::totals::take(&self.db, self.meta(r), "\"Регистратор\" = ?1", me)? {
                self.db.run(&format!("DELETE FROM \"{t}\" WHERE \"Регистратор\" = ?1"), me)?;
                crate::totals::clean(&self.db, self.meta(r))?;
            }
            let moved = self.displace(r, keys)?;
            if self.meta(r).kind == Kind::Calc { self.recalcs(r, &old, &moved, None)?; self.clear_recalcs(r, me)?; }
        }
        Ok(())
    }
    pub(crate) fn registers(&self, m: &MetaObj) -> Vec<usize> { m.registers.iter().copied().filter(|r| self.meta(*r).field("регистратор").is_some()).collect() }
    fn delete(&self, o: &Rc<Obj>, d: &Data) -> Res<()> {
        if d.is_new.get() { return Ok(()); }
        let m = self.meta(d.meta);
        self.atomic(|| {
            let mut a = vec![Value::Bool(false)];
            self.event(o, d.meta, "передудалением", &mut a)?;
            refused(m, &a, 0, "удалить")?;
            let me = [Sql::Blob(db::ref_blob(&self.cfg, d.meta, &d.id.get()))];
            self.need("delete", d.meta)?;
            self.check_rows("delete", d.meta, "\"Ссылка\" = ?1", &me)?;
            self.freely_if(self.object_flag(m, "UnpostInPrivilegedMode"), || self.drop_records(m, &me, false))?;
            self.sequences(d, m, false)?;
            self.drop_led(d.meta, &d.id.get())?;
            self.turn(d, m, &me[0])?;
            for t in &m.tabs { self.db.run(&format!("DELETE FROM \"{}_{}\" WHERE \"Ссылка\" = ?1", m.table(), t.name), &me)?; }
            self.db.run(&format!("DELETE FROM \"{}\" WHERE \"Ссылка\" = ?1", m.table()), &me)?;
            // the other side gets `УдалениеОбъекта`
            self.auto_register(d.meta, &[vec![Value::Ref(d.meta, d.id.get())]], &d.exchange)?;
            self.journal_data(d, "_$Data$_.Delete");
            if m.kind == Kind::Process { self.forget_way(&d.id.get())? }
            Ok(())
        })?;
        d.is_new.set(true);
        Ok(())
    }
    /// Tables that share numbers with this one, and the condition of the period of a number.
    fn numbers(&self, d: &Data, m: &MetaObj) -> Res<(Vec<String>, String)> {
        let t = match &m.numerator { Some(n) => self.cfg.objects.iter().filter(|o| o.numerator.as_ref() == Some(n)).map(MetaObj::table).collect(), None => vec![m.table()] };
        let w = match (m.field("дата").map(|i| d.fields.borrow()[i].clone()), value::trunc(0, m.number_period)) {
            (Some(Value::Date(t)), Some(_)) => format!("\"Дата\" >= {} AND \"Дата\" < {}", value::trunc(t, m.number_period).unwrap_or(0), value::next_period(t, m.number_period).unwrap_or(i64::MAX)),
            _ => self.series(d, m)?.unwrap_or_else(|| "1=1".into()),
        };
        Ok((t, w))
    }
    /// The next number or code, when it is empty.
    fn number(&self, o: &Rc<Obj>, d: &Data, m: &MetaObj, prefix: Option<&Value>) -> Res<()> {
        let Some(i) = m.field("номер").or_else(|| m.field("код")) else { return Ok(()) };
        let empty = match &d.fields.borrow()[i] { Value::Str(s) => s.trim().is_empty(), Value::Num(n) => n.is_zero(), _ => true };
        // folders have codes of their own only when they are given
        if !empty || !m.autonumber { return Ok(()); }
        let mut a = vec![Value::Bool(true), prefix.cloned().unwrap_or(Value::str(""))];
        self.event(o, d.meta, if m.field("номер").is_some() { "приустановкеновогономера" } else { "приустановкеновогокода" }, &mut a)?;
        if !matches!(a[0], Value::Bool(true)) { return Ok(()); }
        let prefix = if m.code_text { self.text(&a[1])? } else { String::new() };
        let col = &m.fields[i].name;
        let (len, p) = (m.code_len, prefix.chars().count());
        if p >= len { return Err(format!("Префикс «{prefix}» не короче номера: {}", m.name).into()); }
        let (tables, period) = self.numbers(d, m)?;
        let rest = format!("substr(\"{col}\", {})", p + 1);
        let digits = if self.db.is_pg() { format!("{rest} COLLATE \"C\" !~ '[^0-9]'") } else { format!("{rest} NOT GLOB '*[^0-9]*'") };
        let w = if m.code_text { format!("length(\"{col}\") = {len} AND substr(\"{col}\", 1, {p}) = ?1 AND {digits}") } else { "1=1".into() };
        let w = match self.series(d, m)? { Some(s) => format!("{w} AND {s}"), None => w };
        let date = m.field("дата").and_then(|i| if let Value::Date(t) = d.fields.borrow()[i] { Some(t) } else { None });
        let key = |x: &str| db::period_key(&self.db, m.number_period, x);
        let within = date.and_then(|t| Some(format!("{} = {} AND", key("\"Дата\"")?, key(&t.to_string())?))).unwrap_or_default();
        let mut n = 0u128;
        let like = if m.code_text { vec![Sql::Text(prefix.clone())] } else { vec![] };
        let last = |t: &String| {
            // from the end of the index to the first that suits
            let (what, from) = if m.code_text { (rest.clone(), format!("\"{col}\" >= ?1 AND \"{col}\" < ?1 || '\u{10ffff}' AND")) } else { (format!("\"{col}\""), String::new()) };
            // PostgreSQL takes so many conditions for a row or two and sorts the whole table: `OFFSET 0` keeps them out of the walk along the index
            if self.db.is_pg() { return format!("SELECT {what} FROM (SELECT * FROM \"{t}\" WHERE {within} {from} \"{col}\" IS NOT NULL ORDER BY \"{col}\" DESC OFFSET 0) AS x WHERE {w} LIMIT 1") }
            format!("SELECT {what} FROM \"{t}\" WHERE {within} {from} \"{col}\" IS NOT NULL AND {w} ORDER BY \"{col}\" DESC LIMIT 1")
        };
        let taken = self.db.next_number(&tables, &format!("{prefix} {w} {period}"), || {
            let all: Vec<String> = tables.iter().map(|t| format!("SELECT ({})::numeric AS n", last(t))).collect();
            format!("SELECT max(n) FROM ({}) AS x", all.join(" UNION ALL ")).replace("?1", &format!("'{}'", prefix.replace('\'', "''")))
        })?;
        if let Some(t) = taken { n = t - 1 } else { for t in &tables { self.db.lock(t)?; } }
        for t in tables.iter().filter(|_| taken.is_none()) {
            let last = self.db.rows(&last(t), &like)?;
            n = n.max(match last.first().and_then(|r| r.first()) { Some(Sql::Text(s)) => s.parse().unwrap_or(0), Some(Sql::Num(n)) => n.trunc().try_into().unwrap_or(0), _ => 0 });
        }
        let s = format!("{prefix}{:0w$}", n + 1, w = len - p);
        if s.chars().count() > len { return Err(format!("Кончились номера: {}", m.name).into()); }
        d.fields.borrow_mut()[i] = if m.code_text { Value::str(&s) } else { Value::Num(s.parse().map_err(e)?) };
        Ok(())
    }
    fn check_unique(&self, d: &Data, m: &MetaObj) -> Res<()> {
        let Some(i) = m.field("номер").or_else(|| m.field("код")).filter(|_| m.unique) else { return Ok(()) };
        let v = d.fields.borrow()[i].clone();
        if matches!(&v, Value::Str(s) if s.trim().is_empty()) { return Ok(()); }
        let (tables, period) = self.numbers(d, m)?;
        for t in tables {
            let p = [db::store(&self.cfg, &m.fields[i].ty, &v)?, Sql::Blob(db::ref_blob(&self.cfg, d.meta, &d.id.get()))];
            if !self.db.rows(&format!("SELECT 1 FROM \"{t}\" WHERE \"{}\" = ?1 AND \"Ссылка\" <> ?2 AND {period} LIMIT 1", m.fields[i].name), &p)?.is_empty() { return Err(format!("Значение «{}» поля «{}» не уникально", v.text(), m.fields[i].name).into()); }
        }
        Ok(())
    }

    /// An error when a row under the condition is out of the restrictions of a right.
    fn check_rows(&self, right: &str, meta: usize, w: &str, p: &[Sql]) -> Res<()> { if crate::query::access::rows_allowed(self, right, meta, w, p)? { Ok(()) } else { Err(self.refusal(right, meta).into()) } }

    // ---- sequences
    /// The condition and its parameters from `Новый Структура("Измерение", …)`.
    fn of_dims(&self, m: &MetaObj, f: Option<&Value>) -> Res<(String, Vec<Sql>)> {
        let (mut w, mut p) = (vec!["1=1".to_string()], vec![]);
        if let Some(Value::Obj(o)) = f {
            let Obj::Struct(s) = &**o else { return Err("Отбор должен быть структурой".into()) };
            for n in s.borrow().iter() {
                let f = m.fields.iter().find(|f| f.role == Role::Dim && f.low == *n.low).ok_or_else(|| Exc::from(format!("Нет измерения «{}»", n.name)))?;
                p.push(db::store(&self.cfg, &f.ty, &db::fit(&f.ty, &n.value))?);
                w.push(format!("\"{}\" = ?{}", f.name, p.len()));
            }
        }
        Ok((w.join(" AND "), p))
    }
    /// Different values of the dimensions among the documents and the boundaries of a sequence.
    fn sequence_dims(&self, m: &MetaObj, w: &str, p: &[Sql]) -> Res<Vec<Vec<Value>>> {
        if m.fields.len() == 2 { return Ok(vec![vec![]]); }
        let mut seen = std::collections::HashSet::new();
        let mut v = self.select(&format!("\"{}\" WHERE {w}", m.table()), &m.fields[2..], p)?;
        v.extend(self.select(&format!("\"{}_Границы\" WHERE {w}", m.table()), &m.fields[2..], p)?);
        v.retain(|d| seen.insert(d.iter().map(Key::of).collect::<Vec<_>>()));
        Ok(v)
    }
    fn dims_where(&self, m: &MetaObj, dims: &[Value]) -> Res<(String, Vec<Sql>)> {
        let (mut w, mut p) = (vec!["1=1".to_string()], vec![]);
        for (f, v) in m.fields[2..].iter().zip(dims) { p.push(db::store(&self.cfg, &f.ty, v)?); w.push(format!("\"{}\" = ?{}", f.name, p.len())); }
        Ok((w.join(" AND "), p))
    }
    /// The boundary is the last document that stands in its order; without one nothing is in order yet.
    fn bound(&self, m: &MetaObj, dims: &[Value]) -> Res<Option<Vec<Value>>> { let (w, p) = self.dims_where(m, dims)?; Ok(self.select(&format!("\"{}_Границы\" WHERE {w}", m.table()), &m.fields[..2], &p)?.pop()) }
    fn set_bound(&self, m: &MetaObj, dims: &[Value], at: Option<&[Value]>) -> Res<()> {
        let (w, p) = self.dims_where(m, dims)?;
        let t = format!("{}_Границы", m.table());
        self.db.run(&format!("DELETE FROM \"{t}\" WHERE {w}"), &p)?;
        if let Some(at) = at { self.insert(&t, None, &m.fields, &[at, dims].concat(), None)?; }
        Ok(())
    }
    fn order(&self, v: &[Value]) -> Res<(i64, Vec<u8>)> { Ok((if let Value::Date(d) = v[0] { d } else { 0 }, if let Sql::Blob(b) = db::to_sql(&self.cfg, &v[1])? { b } else { vec![] })) }
    /// Documents of a sequence after its boundary, not later than the given moment.
    fn stale(&self, m: &MetaObj, to: Option<&Value>, f: Option<&Value>) -> Res<Vec<Vec<Value>>> {
        let to = to.map(moment).transpose()?;
        // a date alone takes all documents of that second
        let to = to.map(|t| Ok::<_, Exc>((self.order(&t)?, matches!(t[1], Value::Ref(..))))).transpose()?;
        let (w, p) = self.of_dims(m, f)?;
        let mut out = vec![];
        for r in self.select(&format!("\"{}\" WHERE {w} ORDER BY \"Период\", \"Регистратор\"", m.table()), &m.fields, &p)? {
            let o = self.order(&r)?;
            if to.as_ref().is_some_and(|(t, exact)| if *exact { o > *t } else { o.0 > t.0 }) { continue; }
            if match self.bound(m, &r[2..])? { Some(b) => o > self.order(&b)?, None => true } { out.push(r) }
        }
        Ok(out)
    }
    /// A posted document takes its place in its sequences; what comes after it is no longer in order.
    fn sequences(&self, d: &Data, doc: &MetaObj, on: bool) -> Res<()> {
        for m in self.cfg.objects.iter().filter(|o| o.kind == Kind::Sequence && doc.fills && o.documents.contains(&d.meta)) {
            let t = m.table();
            self.db.lock(&t)?;
            let me = Value::Ref(d.meta, d.id.get());
            let id = [db::to_sql(&self.cfg, &me)?];
            let old = self.select(&format!("\"{t}\" WHERE \"Регистратор\" = ?1"), &m.fields, &id)?.pop();
            self.db.run(&format!("DELETE FROM \"{t}\" WHERE \"Регистратор\" = ?1"), &id)?;
            let new = on.then(|| {
                let f = d.fields.borrow();
                let mut r = vec![doc.field("дата").map_or(Value::Date(0), |i| f[i].clone()), me.clone()];
                for (x, (_, from)) in m.fields[2..].iter().zip(&m.columns) { r.push(from.iter().find(|c| c.0 == d.meta).and_then(|c| doc.field(&c.1.to_lowercase())).map_or_else(|| db::default(&x.ty), |i| db::fit(&x.ty, &f[i]))) }
                r
            });
            let same = |a: &[Value], b: &[Value]| a.iter().zip(b).all(|(a, b)| a.eq(b));
            let before = |r: &[Value]| -> Res<Option<Vec<Value>>> {
                let (w, mut p) = self.dims_where(m, &r[2..])?;
                p.extend([db::to_sql(&self.cfg, &r[0])?, db::to_sql(&self.cfg, &r[1])?]);
                let (a, b) = (p.len() - 1, p.len());
                Ok(self.select(&format!("\"{t}\" WHERE {w} AND (\"Период\" < ?{a} OR (\"Период\" = ?{a} AND \"Регистратор\" < ?{b})) ORDER BY \"Период\" DESC, \"Регистратор\" DESC LIMIT 1"), &m.fields[..2], &p)?.pop())
            };
            if let Some(o) = old.filter(|o| !new.as_ref().is_some_and(|n| same(o, n))) {
                if let Some(b) = self.bound(m, &o[2..])? { if self.order(&o)? <= self.order(&b)? { self.set_bound(m, &o[2..], before(&o)?.as_deref())?; } }
            }
            let Some(n) = new else { continue };
            let bound = self.bound(m, &n[2..])?.map(|b| self.order(&b)).transpose()?;
            let next = || -> Res<bool> { let prev = before(&n)?.map(|p| self.order(&p)).transpose()?; Ok(m.moves && prev <= bound) };
            if bound.as_ref().is_some_and(|b| self.order(&n).is_ok_and(|n| n <= *b)) || next()? { self.set_bound(m, &n[2..], Some(&n[..2]))?; }
            self.insert(&t, None, &m.fields, &n, None)?;
        }
        Ok(())
    }

    // ---- register records
    pub(crate) fn write_sets(&self, d: &Data) -> Res<()> {
        let sets = d.sets.borrow().clone();
        self.lock_sets(&sets)?;
        for o in &sets {
            if let Obj::RecordSet(s) = &**o { if s.write.get() {
                // the records of a document that is being loaded come from the same sender (assumption)
                if let (Obj::Struct(from), Obj::Struct(to)) = (&*d.exchange, &*s.exchange) { for n in from.borrow().iter().filter(|n| &*n.low != "получатели") { if let Some(x) = to.borrow_mut().iter_mut().find(|x| x.low == n.low) { x.value = n.value.clone() } } }
                self.write_set(o, true)?;
                s.write.set(false);
            } }
        }
        Ok(())
    }
    /// Sets or takes off an element of `Отбор`.
    pub(crate) fn filter(&self, o: &Rc<Obj>, i: usize, v: Option<Value>) -> Res<()> {
        let Obj::RecordSet(s) = &**o else { return Ok(()) };
        let v = v.map(|v| db::fit(&self.meta(s.meta).fields[i].ty, &v));
        let mut f = s.filter.borrow_mut();
        f.retain(|x| x.0 != i);
        f.extend(v.map(|v| (i, v)));
        Ok(())
    }
    fn where_of(&self, s: &RecordSet) -> Res<(String, Vec<Sql>)> {
        let m = self.meta(s.meta);
        let (mut w, mut p) = (vec!["1=1".to_string()], vec![]);
        for (i, v) in s.filter.borrow().iter() { p.push(db::store(&self.cfg, &m.fields[*i].ty, v)?); w.push(format!("\"{}\" = ?{}", m.fields[*i].name, p.len())); }
        Ok((w.join(" AND "), p))
    }
    pub(crate) fn stored_rows(&self, s: &RecordSet) -> Res<Vec<Rc<Obj>>> {
        let m = self.meta(s.meta);
        let (w, p) = self.where_of(s)?;
        let order = if m.field("номерстроки").is_some() { " ORDER BY \"НомерСтроки\"" } else { "" };
        Ok(self.look(&format!("\"{}\" WHERE {w}{order}", m.table()), &m.fields, &p)?.into_iter().map(|r| Rc::new(Obj::Record(Record { meta: s.meta, tab: None, fields: RefCell::new(r), more: Default::default() }))).collect())
    }
    /// `replace`: the records under the filter go away first.
    pub(crate) fn write_set(&self, o: &Rc<Obj>, replace: bool) -> Res<()> { self.write_set_as(o, replace, [false, true, true]) }
    /// `how`, for a calculation register: `ТолькоЗапись`, `ЗаписыватьФактическийПериодДействия`, `ЗаписыватьПерерасчеты`.
    pub(crate) fn write_set_as(&self, o: &Rc<Obj>, replace: bool, how: [bool; 3]) -> Res<()> { self.write_set_way(o, Way::of(replace), how) }
    /// The parameter `Замещение` of `Записать`: Булево or `РежимЗамещения`.
    pub(crate) fn write_set_by(&self, o: &Rc<Obj>, by: Option<&Value>) -> Res<()> {
        let way = match by {
            None => Way::Replace,
            Some(Value::Sys(k, v)) if &**k == "РежимЗамещения" => match &**v { "Замещение" => Way::Replace, "Добавление" => Way::Add, "Обновление" => Way::Update, "Слияние" => Way::Merge, _ => Way::Delete },
            Some(v) => Way::of(crate::interp::truth(v)?),
        };
        if let Obj::RecordSet(s) = &**o { let m = self.meta(s.meta); if way > Way::Replace && (m.kind != Kind::Info || m.field("регистратор").is_some()) { return Err(format!("Регистр «{}»: этот режим замещения есть только у независимых регистров сведений", m.name).into()) } }
        self.write_set_way(o, way, [false, true, true])
    }
    fn write_set_way(&self, o: &Rc<Obj>, way: Way, how: [bool; 3]) -> Res<()> {
        self.atomic(|| {
            self.write_set_steps(o, way, how)?;
            // records of a document are a part of its own event
            if let Obj::RecordSet(s) = &**o { if self.meta(s.meta).field("регистратор").is_none() { self.journal_meta(s.meta, "_$Data$_.Update") } }
            Ok(())
        })
    }
    fn write_set_steps(&self, o: &Rc<Obj>, way: Way, [only, actual, again]: [bool; 3]) -> Res<()> {
        let Obj::RecordSet(s) = &**o else { return Ok(()) };
        let m = self.meta(s.meta);
        let rec = m.field("регистратор");
        if let Some(i) = rec { if !s.filter.borrow().iter().any(|f| f.0 == i) { return Err(format!("Регистр «{}» подчинён регистратору: нужен отбор по регистратору", m.name).into()); } }
        let replace = way == Way::Replace;
        let object = (m.kind == Kind::Recalc).then_some(0);
        if let Some(i) = object { if replace && !s.filter.borrow().iter().any(|f| f.0 == i) { return Err(format!("Перерасчёт «{}»: запись с замещением требует отбора по объекту перерасчёта", m.name).into()); } }
        let args = || { let mut a = vec![Value::Bool(false), way.value()]; if m.kind == Kind::Calc { a.extend([only, actual, again].map(Value::Bool)) } a };
        let mut a = args();
        self.event(o, s.meta, "передзаписью", &mut a)?;
        refused(m, &a, 0, "записать")?;
        let table = m.table();
        let (w, p) = self.where_of(s)?;
        if crate::locks::narrow(m) { self.lock_written(s, replace, &w, &p)?; } else { self.db.lock(&table)?; }
        self.need("update", s.meta)?;
        if replace { self.check_rows("update", s.meta, &w, &p)?; }
        let mut touched = self.calc_keys(s.meta, &w, &p)?;
        let again = again && !only && self.has_recalcs(s.meta);
        let old = if m.kind == Kind::Calc && (only || again) { self.select(&format!("\"{table}\" WHERE {w} ORDER BY \"НомерСтроки\""), &m.fields, &p)? } else { vec![] };
        // records that are added go after those of the recorder
        let last = match (rec, m.kind == Kind::Calc && !replace) { (Some(i), true) => { let f = s.filter.borrow(); let v = f.iter().find(|f| f.0 == i).map_or(Ok(Sql::Null), |f| db::store(&self.cfg, &m.fields[i].ty, &f.1))?; match self.select(&format!("\"{table}\" WHERE \"Регистратор\" = ?1 ORDER BY \"НомерСтроки\" DESC LIMIT 1"), &[m.fields[m.field("номерстроки").ok_or("нет поля НомерСтроки")?].clone()], &[v])?.pop() { Some(r) => crate::interp::idx(&r[0])?, None => 0 } } _ => 0 };
        // all records under the filter leave the totals and come back with the new ones
        let there = crate::totals::take(&self.db, m, &w, &p)?;
        if replace && there { self.db.run(&format!("DELETE FROM \"{table}\" WHERE {w}"), &p)?; }
        // the key of a record: independent registers have one record for it
        let mut accounts = HashMap::new();
        let key: Vec<usize> = (0..m.fields.len()).filter(|i| m.fields[*i].role == Role::Dim || m.fields[*i].low == "период").collect();
        for (i, r) in s.rows.borrow().iter().enumerate() {
            let Obj::Record(r) = &**r else { continue };
            if rec.is_some() { self.row_set(r, "номерстроки", Value::int((last + i) as i64 + 1))?; }
            for (k, v) in s.filter.borrow().iter() {
                let mut f = r.fields.borrow_mut();
                if Some(*k) == rec || Some(*k) == object && matches!(f[*k], Value::Undefined | Value::Ref(_, [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])) { f[*k] = v.clone() } else if !f[*k].eq(v) { return Err(format!("Запись регистра «{}» не подходит отбору по полю «{}»", m.name, m.fields[*k].name).into()); }
            }
            if let Some(k) = m.field("период") {
                let Value::Date(d) = r.fields.borrow()[k] else { return Err("Неверный период".into()) };
                if d == 0 { return Err(format!("Не задан период записи регистра «{}»", m.name).into()); }
                if m.periodic { r.fields.borrow_mut()[k] = Value::Date(value::trunc(d, m.period).unwrap_or(d)); }
            }
            if !m.manners.filled.is_empty() && way != Way::Delete { self.check_dims(m, r)? }
            if m.kind == Kind::Info {
                let f = r.fields.borrow();
                let p = key.iter().map(|k| db::store(&self.cfg, &m.fields[*k].ty, &f[*k])).collect::<Result<Vec<_>, _>>()?;
                let w: Vec<String> = key.iter().enumerate().map(|(n, k)| format!("\"{}\" = ?{}", m.fields[*k].name, n + 1)).collect();
                let w = if w.is_empty() { "1=1".to_string() } else { w.join(" AND ") };
                let there = !self.db.rows(&format!("SELECT 1 FROM \"{table}\" WHERE {w} LIMIT 1"), &p)?.is_empty();
                if way > Way::Replace {
                    if there { self.check_rows("update", s.meta, &w, &p)?; self.db.run(&format!("DELETE FROM \"{table}\" WHERE {w}"), &p)?; }
                    if way == Way::Delete || way == Way::Update && !there { continue }
                } else if there { return Err(format!("Запись с такими ключевыми полями существует: регистр «{}»", m.name).into()); }
            }
            if m.kind == Kind::Ledger { self.entry(m, r, &mut accounts)?; }
            if m.kind == Kind::Calc { self.calculation(m, r)?; }
            if m.kind == Kind::Recalc {
                let f = r.fields.borrow();
                for k in 0..2 { if !matches!(f[k], Value::Ref(_, id) if id != [0; 16]) { return Err(format!("Не задано поле «{}» записи перерасчёта «{}»", m.fields[k].name, m.name).into()); } }
                if !self.add_recalc(m, &f)? { return Err(format!("Запись с такими ключевыми полями существует: перерасчёт «{}»", m.name).into()); }
                continue;
            }
            self.insert(&table, None, &m.fields, &r.fields.borrow(), None)?;
            if !replace && rec.is_none() && self.limited() {
                let f = r.fields.borrow();
                let p = key.iter().map(|k| db::store(&self.cfg, &m.fields[*k].ty, &f[*k])).collect::<Result<Vec<_>, _>>()?;
                let w: String = key.iter().enumerate().map(|(n, k)| format!(" AND \"{}\" = ?{}", m.fields[*k].name, n + 1)).collect();
                self.check_rows("update", s.meta, &format!("1=1{w}"), &p)?;
            }
        }
        // records that are only added stand beside others, and those are not touched
        if replace || rec.is_some() { self.check_rows("update", s.meta, &w, &p)?; }
        crate::totals::give(&self.db, m, &w, &p, there)?;
        self.auto_register(s.meta, &self.set_keys(s)?, &s.exchange)?;
        touched.extend(self.calc_keys(s.meta, &w, &p)?);
        if only {
            // only resources and attributes may be new: the periods and what depends on them stay as they are
            let same = |a: &[Value], b: &[Value]| m.fields.iter().enumerate().filter(|(_, f)| matches!(f.role, Role::Std | Role::Dim)).all(|(i, _)| a[i].eq(&b[i]));
            let rows = s.rows.borrow();
            if !replace || rows.len() != old.len() || !rows.iter().zip(&old).all(|(r, o)| matches!(&**r, Obj::Record(r) if same(&r.fields.borrow(), o))) { return Err(format!("Регистр «{}»: в режиме «ТолькоЗапись» можно менять только ресурсы и реквизиты записанного набора", m.name).into()); }
        } else if m.kind == Kind::Calc {
            let moved = if actual { self.displace(s.meta, touched)? } else { vec![] };
            if again {
                let mut all = old;
                for r in s.rows.borrow().iter() { if let Obj::Record(r) = &**r { all.push(r.fields.borrow().clone()) } }
                let me = s.filter.borrow().iter().find(|f| Some(f.0) == rec).map(|f| f.1.clone()).unwrap_or(Value::Undefined);
                self.recalcs(s.meta, &all, &moved, Some((&me, last)))?;
                // the set is as good as calculated anew
                if replace && s.filter.borrow().len() == 1 { self.clear_recalcs(s.meta, &[db::store(&self.cfg, &m.fields[rec.unwrap_or(0)].ty, &me)?])?; }
            }
        }
        let mut a = args();
        self.event(o, s.meta, "призаписи", &mut a)?;
        refused(m, &a, 0, "записать")?;
        if !replace && matches!(m.kind, Kind::Calc | Kind::Recalc) { s.rows.borrow_mut().clear() }
        Ok(())
    }
    /// A calculation record before it is written: periods go down to their start, the action period is a whole one when it is not given.
    pub(crate) fn calculation(&self, m: &MetaObj, r: &Record) -> Res<()> {
        let get = |n: &str| m.field(n).map(|i| r.fields.borrow()[i].clone());
        let date = |n: &str| match get(n) { Some(Value::Date(d)) => d, _ => 0 };
        let put = |n: &str, d: i64| self.row_set(r, n, Value::Date(d));
        let start = date("периодрегистрации");
        if start == 0 { return Err(format!("Не задан период регистрации записи регистра «{}»", m.name).into()); }
        put("периодрегистрации", value::trunc(start, m.period).unwrap_or(start))?;
        let kind = match get("видрасчета") { Some(Value::Ref(k, id)) if id != [0; 16] => Value::Ref(k, id), _ => return Err(format!("Не задан вид расчёта записи регистра «{}»", m.name).into()) };
        if m.field("периоддействия").is_some() {
            let p = match date("периоддействия") { 0 => start, d => d };
            let p = value::trunc(p, m.period).unwrap_or(p);
            put("периоддействия", p)?;
            if date("периоддействияначало") == 0 { put("периоддействияначало", p)? }
            if date("периоддействияконец") == 0 { put("периоддействияконец", value::next_period(p, m.period).unwrap_or(p + 1) - 1)? }
            if date("периоддействияконец") < date("периоддействияначало") { return Err(format!("Регистр «{}»: период действия кончается раньше, чем начинается", m.name).into()); }
            if m.field("базовыйпериодначало").is_some() && truth(&self.freely(|| self.get(&kind, "периоддействиябазовый"))?)? { put("базовыйпериодначало", date("периоддействияначало"))?; put("базовыйпериодконец", date("периоддействияконец"))? }
        }
        Ok(())
    }
    /// Values of the dimensions of the records under a condition: these compete for the time. Empty for a register without action periods.
    fn calc_keys(&self, reg: usize, w: &str, p: &[Sql]) -> Res<Vec<Vec<Value>>> {
        let m = self.meta(reg);
        if m.kind != Kind::Calc || m.field("периоддействия").is_none() { return Ok(vec![]); }
        let dims: Vec<_> = m.fields.iter().filter(|f| f.role == Role::Dim).cloned().collect();
        if dims.is_empty() { return Ok(vec![vec![]]); }
        self.select(&format!("\"{}\" WHERE {w}", m.table()), &dims, p)
    }
    /// Actual action periods of records with these dimensions, anew. A record gives way to displacing types of its registration period and to
    /// what earlier periods have taken; a reversal frees the time of an earlier record of its type.
    /// Gives the recorder and the number of each record that has another actual period now; nothing when no recalculation asks for it.
    fn displace(&self, reg: usize, keys: Vec<Vec<Value>>) -> Res<Vec<(Value, Value)>> {
        let m = self.meta(reg);
        let (mut moved, watch) = (vec![], self.has_recalcs(reg));
        let Some(chart) = m.chart else { return Ok(moved) };
        let mut seen = std::collections::HashSet::new();
        let c = self.meta(chart);
        let all = |n: &str| m.fields.iter().find(|f| f.name == n).cloned().ok_or_else(|| Exc::from("Нет поля регистра расчёта"));
        let mut over: Option<Vec<(Value, Value)>> = None;
        for k in keys {
            if !seen.insert(k.iter().map(Key::of).collect::<Vec<_>>()) { continue; }
            if over.is_none() { over = Some(self.displacing(c)?) }
            let over = over.as_deref().unwrap_or(&[]);
            let beats = |a: &Value, b: &Value| over.iter().any(|(x, y)| x.eq(b) && y.eq(a));
            let (mut w, mut p) = (vec!["1=1".to_string()], vec![]);
            for (f, v) in m.fields.iter().filter(|f| f.role == Role::Dim).zip(&k) { p.push(db::store(&self.cfg, &f.ty, v)?); w.push(format!("\"{}\" = ?{}", f.name, p.len())); }
            let w = w.join(" AND ");
            let f = ["Регистратор", "НомерСтроки", "ПериодРегистрации", "ВидРасчета", "ПериодДействияНачало", "ПериодДействияКонец", "Сторно", "Активность"].iter().map(|n| all(n)).collect::<Res<Vec<_>>>()?;
            let rows = self.select(&format!("\"{}\" WHERE {w} ORDER BY \"ПериодРегистрации\"", m.table()), &f, &p)?;
            let out = format!("{}_ФПД", m.table());
            let mut was: Vec<Vec<(i64, i64)>> = vec![];
            if watch {
                for r in &rows {
                    let p = [db::store(&self.cfg, &f[0].ty, &r[0])?, db::store(&self.cfg, &f[1].ty, &r[1])?];
                    was.push(self.periods(&format!("\"{out}\" WHERE \"Регистратор\" = ?1 AND \"НомерСтроки\" = ?2"), &f[4..6], &p)?);
                }
            }
            let mut now = vec![vec![]; was.len()];
            let place: HashMap<(Key, Key), usize> = if watch { rows.iter().enumerate().map(|(i, r)| ((Key::of(&r[0]), Key::of(&r[1])), i)).collect() } else { HashMap::new() };
            let ids: Vec<(Value, Value)> = if watch { rows.iter().map(|r| (r[0].clone(), r[1].clone())).collect() } else { vec![] };
            for r in &rows { self.db.run(&format!("DELETE FROM \"{out}\" WHERE \"Регистратор\" = ?1 AND \"НомерСтроки\" = ?2"), &[db::store(&self.cfg, &f[0].ty, &r[0])?, db::store(&self.cfg, &f[1].ty, &r[1])?])?; }
            let on = |v: &Value| matches!(v, Value::Bool(true));
            // whole days: from the first one up to the day after the last
            let span = |r: &[Value]| match (&r[4], &r[5]) { (Value::Date(a), Value::Date(b)) => (a.div_euclid(value::DAY) * value::DAY, (b.div_euclid(value::DAY) + 1) * value::DAY), _ => (0, 0) };
            let rows: Vec<&Vec<Value>> = rows.iter().filter(|r| on(&r[7])).collect();
            let mut taken: Vec<(Value, Vec<(i64, i64)>)> = vec![];
            for part in rows.chunk_by(|a, b| a[2].eq(&b[2])) {
                let mut got: Vec<(&Vec<Value>, Vec<(i64, i64)>)> = vec![];
                for r in part.iter().filter(|r| on(&r[6])) {
                    let mut back = vec![];
                    for t in taken.iter_mut().filter(|t| t.0.eq(&r[3])) { let (a, b) = span(r); back.extend(t.1.iter().map(|x| (x.0.max(a), x.1.min(b))).filter(|x| x.0 < x.1)); t.1 = cut(&t.1, (a, b)); }
                    got.push((r, back));
                }
                let mut new = vec![];
                for r in part.iter().filter(|r| !on(&r[6])) {
                    let mut s = vec![span(r)];
                    for t in taken.iter().filter(|t| t.0.eq(&r[3]) || beats(&t.0, &r[3]) || beats(&r[3], &t.0)) { for x in &t.1 { s = cut(&s, *x) } }
                    for q in part.iter().filter(|q| !on(&q[6]) && beats(&q[3], &r[3])) { s = cut(&s, span(q)) }
                    new.push((r[3].clone(), s.clone()));
                    got.push((r, s));
                }
                taken.extend(new);
                let f = [f[0].clone(), f[1].clone(), f[4].clone(), f[5].clone()];
                for (r, s) in &got { if let Some(i) = place.get(&(Key::of(&r[0]), Key::of(&r[1]))) { now[*i] = s.iter().map(|(a, b)| (*a, b - 1)).collect::<Vec<_>>(); now[*i].sort_unstable() } }
                for (r, s) in got { for (a, b) in s { self.insert(&out, None, &f, &[r[0].clone(), r[1].clone(), Value::Date(a), Value::Date(b - 1)], None)?; } }
            }
            moved.extend(ids.into_iter().zip(was.iter().zip(&now)).filter(|(_, (a, b))| a != b).map(|x| x.0));
        }
        Ok(moved)
    }
    /// An accounting record before it is written: subcontos stand as in the account, what the account does not keep is empty.
    fn entry(&self, m: &MetaObj, r: &Record, known: &mut HashMap<[u8; 16], (Vec<Value>, Vec<Value>)>) -> Res<()> {
        let chart = m.chart.ok_or_else(|| format!("У регистра «{}» нет плана счетов", m.name))?;
        let (c, mut any) = (self.meta(chart), false);
        for side in if m.double { &crate::meta::SIDES[..] } else { &[""] } {
            let acc = m.field(&format!("счет{}", side.to_lowercase())).map(|i| r.fields.borrow()[i].clone());
            let (fields, kinds) = match acc {
                Some(Value::Ref(_, id)) if id != [0; 16] => {
                    any = true;
                    if !known.contains_key(&id) {
                        let f = self.read(chart, &id)?.ok_or_else(|| format!("Регистр «{}»: счёт не найден", m.name))?;
                        let k = match c.tabs.first() { Some(t) => self.select(&format!("\"{}_{}\" WHERE \"Ссылка\" = ?1 ORDER BY \"НомерСтроки\"", c.table(), t.name), &t.fields[1..2], &[Sql::Blob(db::ref_blob(&self.cfg, chart, &id))])?.into_iter().map(|mut r| r.remove(0)).collect(), None => vec![] };
                        known.insert(id, (f, k));
                    }
                    known[&id].clone()
                }
                _ => (vec![], vec![]),
            };
            let mut f = r.fields.borrow_mut();
            let slots = self.sub_slots(r.meta, side);
            if kinds.len() > slots.len() { return Err(format!("Регистр «{}»: у счёта «{}» больше субконто, чем допускает план счетов", m.name, fields[c.field("код").unwrap_or(0)].text()).into()); }
            let mut had: Vec<(Value, Value)> = slots.iter().filter(|i| matches!(f[**i], Value::Ref(..))).map(|i| (f[*i].clone(), f[*i + 1].clone())).collect();
            for (n, i) in slots.iter().enumerate() {
                (f[*i], f[*i + 1]) = match kinds.get(n) {
                    Some(k) => (k.clone(), had.iter().position(|h| h.0.eq(k)).map_or_else(|| db::default(&m.fields[*i + 1].ty), |h| had.remove(h).1)),
                    None => (Value::Null, Value::Null),
                };
            }
            if let Some((Value::Ref(k, id), _)) = had.first() {
                let kind = self.text(&Value::Ref(*k, *id))?;
                return Err(match fields.get(c.field("код").unwrap_or(0)) { Some(a) => format!("Регистр «{}»: у счёта «{}» нет субконто «{kind}»", m.name, a.text()), None => format!("Регистр «{}»: субконто «{kind}» без счёта", m.name) }.into());
            }
            for (i, x) in m.fields.iter().enumerate().filter(|(_, x)| !x.flag.is_empty() && x.side == *side) {
                if !c.field(&x.flag).and_then(|k| fields.get(k)).is_some_and(|v| matches!(v, Value::Bool(true))) { f[i] = db::default(&x.ty) }
            }
        }
        if any { Ok(()) } else { Err(format!("Регистр «{}»: в записи нет счёта", m.name).into()) }
    }
    /// A set with the key of this record as its filter.
    pub(crate) fn key_set(&self, r: &Record) -> Res<Rc<Obj>> {
        let m = self.meta(r.meta);
        let o = self.new_set(r.meta, None);
        for (i, f) in m.fields.iter().enumerate().filter(|(_, f)| f.role == Role::Dim || f.low == "период") {
            let mut v = r.fields.borrow()[i].clone();
            if let (true, Value::Date(d)) = (f.low == "период", &v) { v = Value::Date(value::trunc(*d, m.period).unwrap_or(*d)); }
            self.filter(&o, i, Some(v))?;
        }
        Ok(o)
    }
    pub(crate) fn find_record(&self, r: &Record) -> Res<Option<Vec<Value>>> {
        let o = self.key_set(r)?;
        let Obj::RecordSet(s) = &*o else { return Ok(None) };
        let row = self.stored_rows(s)?.pop();
        Ok(row.and_then(|x| if let Obj::Record(x) = &*x { Some(x.fields.borrow().clone()) } else { None }))
    }
    pub(crate) fn read_record(&self, r: &Record) -> Res<()> {
        let found = self.find_record(r)?;
        let m = self.meta(r.meta);
        let mut f = r.fields.borrow_mut();
        match found { Some(x) => *f = x, None => for (i, x) in m.fields.iter().enumerate().filter(|(_, x)| matches!(x.role, Role::Res | Role::Attr)) { f[i] = db::default(&x.ty) } }
        Ok(())
    }
    pub(crate) fn write_record(&self, r: &Record, replace: bool) -> Res<()> {
        let o = self.key_set(r)?;
        if let Obj::RecordSet(s) = &*o {
            let mut f = r.fields.borrow().clone();
            if let (Some(k), true) = (self.meta(r.meta).field("период"), self.meta(r.meta).periodic) { if let Value::Date(d) = f[k] { f[k] = Value::Date(value::trunc(d, self.meta(r.meta).period).unwrap_or(d)); } }
            s.rows.borrow_mut().push(Rc::new(Obj::Record(Record { meta: r.meta, tab: None, fields: RefCell::new(f), more: Default::default() })));
        }
        self.write_set(&o, replace)
    }
}
/// `МоментВремени`, a boundary with one, or a date: the date and the document.
pub(crate) fn moment(v: &Value) -> Res<Vec<Value>> {
    if let Value::Date(d) = v { return Ok(vec![Value::Date(*d), Value::Undefined]); }
    if let Value::Obj(o) = v { match &**o { Obj::Moment(d, r) => return Ok(vec![Value::Date(*d), r.clone()]), Obj::Bound(v, _) if !matches!(v, Value::Obj(o) if matches!(&**o, Obj::Bound(..))) => return moment(v), _ => {} } }
    Err("Нужен момент времени или дата".into())
}
/// The rows of a query as `ТаблицаЗначений`.
fn table_of(r: Rows) -> Value {
    let t = Table::default();
    t.cols.borrow_mut().extend(r.cols.iter().map(|c| { let s = crate::lexer::Sym::new(&c.0); Col { name: s.name, low: s.low, ty: c.1.clone() } }));
    for x in r.rows { t.push(x); }
    Value::obj(Obj::Table(t))
}
/// Intervals without the given one.
pub(crate) fn cut(v: &[(i64, i64)], x: (i64, i64)) -> Vec<(i64, i64)> { v.iter().flat_map(|(a, b)| [(*a, (*b).min(x.0)), ((*a).max(x.1), *b)]).filter(|(a, b)| a < b).collect() }
