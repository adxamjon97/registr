//! `РегламентныеЗадания`: when a job is due, what a base keeps about its jobs, and the scheduler that starts them.
//! The scheduler works only when the program is asked for it (`registr jobs`): a window never starts one.
use crate::db::{Db, R, Sql};
use crate::interp::{Exc, Interp, Res, idx, secs, truth};
use crate::jobs::{Cargo, Order, State, Task, Thing, given, need, pack, unpack};
use crate::meta::N;
use crate::objects::Obj;
use crate::value::{self, DAY, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

// ---- the schedule

/// `РасписаниеРегламентногоЗадания`. Dates are days in seconds, times are seconds of a day, 0: not set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Schedule {
    pub begin: i64, pub end: i64, pub from: i64, pub to: i64,
    /// The time of day and the number of seconds after which a run is stopped.
    pub finish: i64, pub limit: i64,
    /// Seconds between the starts within a day, and at least so many after the end of the run before.
    pub every: i64, pub pause: i64,
    pub week_in_month: i64, pub day_in_month: i64, pub weeks: i64, /** 0: once and never again. */ pub days: i64,
    pub week_days: Vec<i64>, pub months: Vec<i64>, pub daily: Vec<Schedule>,
}
/// Number of the field, both names in the language, the attribute of the dump.
const FIELDS: [(&str, &str, &str); 12] = [("датаначала", "begindate", "BeginDate"), ("датаконца", "enddate", "EndDate"), ("времяначала", "begintime", "BeginTime"), ("времяконца", "endtime", "EndTime"), ("времязавершения", "completiontime", "CompletionTime"), ("интервалзавершения", "completioninterval", "CompletionInterval"),
    ("периодповторавтечениедня", "repeatperiodinday", "RepeatPeriodInDay"), ("паузаповтора", "repeatpause", "RepeatPause"), ("деньнеделивмесяце", "weekdayinmonth", "WeekDayInMonth"), ("деньвмесяце", "dayinmonth", "DayInMonth"), ("периоднедель", "weeksperiod", "WeeksPeriod"), ("периодповторадней", "daysrepeatperiod", "DaysRepeatPeriod")];
impl Schedule {
    fn slot(&mut self, i: usize) -> &mut i64 { match i { 0 => &mut self.begin, 1 => &mut self.end, 2 => &mut self.from, 3 => &mut self.to, 4 => &mut self.finish, 5 => &mut self.limit, 6 => &mut self.every, 7 => &mut self.pause, 8 => &mut self.week_in_month, 9 => &mut self.day_in_month, 10 => &mut self.weeks, _ => &mut self.days } }
    /// `Ext/Schedule.xml` of a job.
    pub fn read(text: &str) -> R<Schedule> {
        let d = roxmltree::Document::parse(text.trim_start_matches('\u{feff}')).map_err(|x| format!("расписание: {x}"))?;
        let r = d.root_element();
        Schedule::of(r.children().find(|c| c.tag_name().name() == "Schedule").unwrap_or(r))
    }
    fn of(n: N) -> R<Schedule> {
        let mut s = Schedule::default();
        for (i, f) in FIELDS.iter().enumerate() {
            let Some(t) = n.attribute(f.2).map(str::trim).filter(|t| !t.is_empty()) else { continue };
            let bad = || format!("расписание: неверное значение {}=\"{t}\"", f.2);
            let digits = || t.chars().filter(char::is_ascii_digit).collect::<String>();
            *s.slot(i) = match i {
                0 | 1 => value::parse_date(&digits()).ok_or_else(bad)?,
                2..=4 => value::parse_date(&format!("00010101{}", digits())).ok_or_else(bad)?,
                _ => t.parse().map_err(|_| bad())?,
            };
        }
        for c in n.children().filter(|c| c.is_element()) {
            let list = || c.text().unwrap_or("").split_whitespace().map(|x| x.parse::<i64>().map_err(|_| format!("расписание: неверное число «{x}»"))).collect::<R<Vec<_>>>();
            match c.tag_name().name() { "WeekDays" => s.week_days = list()?, "Months" => s.months = list()?, "DetailedDailySchedules" => s.daily.push(Schedule::of(c)?), _ => {} }
        }
        Ok(s)
    }
    /// `JobSchedule` of the serializer: attributes and lists inside the element that is open.
    pub(crate) fn to_xml(&self, w: &mut crate::xml::Writer) -> R<()> {
        let mut c = self.clone();
        for (i, f) in FIELDS.iter().enumerate() { let v = *c.slot(i); w.attr(f.2, &match i { 0 | 1 => value::date_text(v, "yyyy-MM-dd"), 2..=4 => value::date_text(v, "HH:mm:ss"), _ => v.to_string() })? }
        for (n, v) in [("WeekDays", &self.week_days), ("Months", &self.months)] { w.simple(n, &v.iter().map(i64::to_string).collect::<Vec<_>>().join(" ")) }
        for d in &self.daily { w.start("DetailedDailySchedules", None); d.to_xml(w)?; w.end()? }
        Ok(())
    }
    /// The element is entered already.
    pub(crate) fn from_xml(r: &mut crate::xml::Reader, attrs: &[(String, String)]) -> R<Schedule> {
        let mut o = "<Schedule".to_string();
        for (n, v) in attrs.iter().filter(|a| FIELDS.iter().any(|f| f.2 == a.0)) { o += &format!(" {n}=\"{}\"", v.replace(['<', '&', '"'], "")) }
        let mut s = Schedule::read(&(o + "/>"))?;
        let list = |t: String| t.split_whitespace().map(|x| x.parse::<i64>().map_err(|_| format!("расписание: неверное число «{x}»"))).collect::<R<Vec<_>>>();
        while r.more()? { let (n, at) = r.enter()?; match n.as_str() { "WeekDays" => s.week_days.extend(list(r.text()?)?), "Months" => s.months.extend(list(r.text()?)?), "DetailedDailySchedules" => { if r.depth() > 50 { return Err("расписание: слишком глубокая вложенность".into()) } s.daily.push(Schedule::from_xml(r, &at)?) } _ => return Err(format!("расписание: лишний элемент «{n}»")) } }
        Ok(s)
    }
    /// The same XML, for the base.
    pub fn write(&self) -> String {
        fn go(s: &Schedule, tag: &str, o: &mut String) {
            let mut c = s.clone();
            *o += &format!("<{tag}");
            for (i, f) in FIELDS.iter().enumerate() { let v = *c.slot(i); *o += &format!(" {}=\"{}\"", f.2, match i { 0 | 1 => value::date_text(v, "yyyy-MM-dd"), 2..=4 => value::date_text(v, "HH:mm:ss"), _ => v.to_string() }) }
            let list = |v: &[i64]| v.iter().map(i64::to_string).collect::<Vec<_>>().join(" ");
            *o += &format!("><WeekDays>{}</WeekDays><Months>{}</Months>", list(&s.week_days), list(&s.months));
            for d in &s.daily { go(d, "DetailedDailySchedules", o) }
            *o += &format!("</{tag}>");
        }
        let mut o = String::new();
        go(self, "Schedule", &mut o);
        o
    }
    /// `ТребуетсяВыполнение`: whether it is time, when the last run began and ended so.
    pub fn due(&self, now: i64, start: Option<i64>, end: Option<i64>) -> bool {
        if self.daily.is_empty() { self.part_due(self, now, start, end) } else { self.daily.iter().any(|p| self.part_due(p, now, start, end)) }
    }
    /// `p`: this schedule or one of the detailed ones: it gives the times, the days are of the whole schedule.
    fn part_due(&self, p: &Schedule, now: i64, start: Option<i64>, end: Option<i64>) -> bool {
        // a window that goes over midnight belongs to the day it opened on
        let night = p.to != 0 && p.to < p.from;
        let day_of = |t: i64| { let s = t.rem_euclid(DAY); t - s - if night && s <= p.to { DAY } else { 0 } };
        let day = day_of(now);
        let (open, t) = (day + p.from, now.rem_euclid(DAY));
        if now < open || !night && (p.to != 0 && t > p.to || p.finish != 0 && t >= p.finish) || !self.day_suits(day, start) { return false }
        let Some(last) = start else { return true };
        if last >= open { return p.every > 0 && now >= last + p.every && end.is_some_and(|e| e >= last && now >= e + p.pause) }
        let gone = (day - day_of(last)) / DAY;
        gone == 0 || self.days > 0 && gone >= self.days
    }
    pub(crate) fn day_suits(&self, day: i64, last: Option<i64>) -> bool {
        let (y, m, d, ..) = value::split_date(day);
        let len = value::days_in_month(y, m);
        let week = |t: i64| t.div_euclid(7 * DAY);
        (self.begin == 0 || day >= self.begin) && (self.end == 0 || day <= self.end)
            && (self.months.is_empty() || self.months.contains(&m)) && (self.week_days.is_empty() || self.week_days.contains(&(day.div_euclid(DAY).rem_euclid(7) + 1)))
            && match self.day_in_month { 0 => true, n if n > 0 => d == n, n => d == len + n + 1 }
            && match self.week_in_month { 0 => true, n if n > 0 => (d - 1) / 7 + 1 == n, n => (len - d) / 7 + 1 == -n }
            && (self.weeks < 2 || match (self.begin, last) { (0, None) => true, (0, Some(l)) => { let n = week(day) - week(l); n == 0 || n >= self.weeks } (b, _) => (week(day) - week(b)) % self.weeks == 0 })
    }
    /// When a run that began at `start` has to be stopped.
    fn deadline(&self, start: i64) -> Option<i64> {
        let by_time = |f: i64| { let t = start - start.rem_euclid(DAY) + f; (f != 0).then_some(if t > start { t } else { t + DAY }) };
        [by_time(self.finish), (self.limit > 0).then_some(start + self.limit)].into_iter().flatten().min()
    }
}
/// Names of all properties, for `ЗаполнитьЗначенияСвойств`.
pub(crate) fn fields() -> Vec<String> { FIELDS.iter().map(|f| f.0).chain(["днинедели", "месяцы", "детальныерасписаниядня"]).map(str::to_string).collect() }
fn at(low: &str) -> Option<usize> { FIELDS.iter().position(|f| f.0 == low || f.1 == low) }
pub fn schedule_value(s: Schedule) -> Value { Value::obj(Obj::Job(Thing::Schedule(Box::new(RefCell::new(s))))) }
pub(crate) fn schedule_of(v: &Value) -> Option<Schedule> { match v { Value::Obj(o) => match &**o { Obj::Job(Thing::Schedule(s)) => Some(s.borrow().clone()), _ => None }, _ => None } }
/// What `Новый РасписаниеРегламентногоЗадания` gives.
pub(crate) fn new_schedule() -> Value { schedule_value(Schedule::default()) }

impl Interp {
    pub(crate) fn schedule_get(&self, s: &Schedule, low: &str) -> Option<Value> {
        let list = |v: &[i64]| Value::obj(Obj::Array(RefCell::new(v.iter().map(|n| Value::int(*n)).collect())));
        Some(match low {
            "днинедели" | "weekdays" => list(&s.week_days), "месяцы" | "months" => list(&s.months),
            "детальныерасписаниядня" | "detaileddailyschedules" => Value::obj(Obj::Array(RefCell::new(s.daily.iter().map(|d| schedule_value(d.clone())).collect()))),
            _ => { let i = at(low)?; let v = *s.clone().slot(i); if i < 5 { Value::Date(v) } else { Value::int(v) } }
        })
    }
    pub(crate) fn schedule_set(&self, s: &RefCell<Schedule>, low: &str, v: &Value) -> Res<()> {
        let list = |v: &Value| { let mut o = vec![]; for i in 0.. { match self.nth(v, i)? { Some(x) => o.push(x), None => break } } Ok::<_, Exc>(o) };
        let nums = |lo: i64, hi: i64| list(v)?.iter().map(|x| secs(x).and_then(|n| if (lo..=hi).contains(&n) { Ok(n) } else { Err(format!("Расписание: число {n} не от {lo} до {hi}").into()) })).collect::<Res<Vec<_>>>();
        match low {
            "днинедели" | "weekdays" => s.borrow_mut().week_days = nums(1, 7)?, "месяцы" | "months" => s.borrow_mut().months = nums(1, 12)?,
            "детальныерасписаниядня" | "detaileddailyschedules" => { let d = list(v)?.iter().map(|x| schedule_of(x).ok_or_else(|| Exc::from("Нужен массив объектов РасписаниеРегламентногоЗадания"))).collect::<Res<_>>()?; s.borrow_mut().daily = d }
            _ => {
                let i = at(low).ok_or("Поле объекта не обнаружено")?;
                let n = match (i, v) { (0 | 1, Value::Date(d)) => d - d.rem_euclid(DAY), (2..=4, Value::Date(d)) => d.rem_euclid(DAY), (0..=4, _) => return Err("Расписание: нужна дата".into()), _ => secs(v)? };
                if n < 0 && !matches!(i, 8 | 9) { return Err("Расписание: число не может быть отрицательным".into()) }
                *s.borrow_mut().slot(i) = n
            }
        }
        Ok(())
    }
    pub(crate) fn schedule_call(&self, s: &Schedule, low: &str, a: &[Value]) -> Res<Option<Value>> {
        if !matches!(low, "требуетсявыполнение" | "executionrequired") { return Ok(None) }
        let date = |i: usize| match given(a, i) { None | Some(Value::Undefined | Value::Date(0)) => Ok(None), Some(Value::Date(d)) => Ok(Some(*d)), _ => Err(Exc::from("ТребуетсяВыполнение: нужна дата")) };
        Ok(Some(Value::Bool(s.due(date(0)?.ok_or("ТребуетсяВыполнение: нужна дата проверки")?, date(1)?, date(2)?))))
    }
}

// ---- what a base keeps

/// Settings that differ from the configuration, jobs made by modules, and the runs.
pub(crate) const TABLES: &str = "CREATE TABLE IF NOT EXISTS \"_РегламентныеЗадания\"(\"Ид\" TEXT PRIMARY KEY, \"Метаданные\" TEXT, \"Использование\" BIGINT, \"Наименование\" TEXT, \"Ключ\" TEXT, \"Пользователь\" TEXT, \"Повторов\" BIGINT, \"Интервал\" BIGINT, \"Расписание\" TEXT, \"Параметры\" TEXT);
CREATE TABLE IF NOT EXISTS \"_ЗапускиЗаданий\"(\"Запуск\" TEXT PRIMARY KEY, \"Ид\" TEXT, \"Начало\" BIGINT, \"Конец\" BIGINT, \"Состояние\" TEXT, \"Ошибка\" TEXT, \"Повтор\" BIGINT);
CREATE INDEX IF NOT EXISTS \"_ЗапускиЗаданий_i\" ON \"_ЗапускиЗаданий\"(\"Ид\", \"Начало\");";
/// How many runs of a job are remembered.
const KEPT: i64 = 100;

/// A job: as the configuration has it, with what was changed in the base.
#[derive(Clone)]
pub struct Setting { pub id: String, /** Its number in `Config::jobs`. */ pub meta: usize, pub on: bool, pub title: String, pub key: String, pub user: String, pub count: i64, pub interval: i64, /** `None`: nobody gave it one, the scheduler does not start it. */ pub schedule: Option<Schedule>, params: Cargo }
/// `РегламентноеЗадание`
pub struct Regular { set: RefCell<Setting>, schedule: RefCell<Rc<Obj>>, params: RefCell<Value>, stored: Cell<bool> }

fn txt(v: &Sql) -> String { if let Sql::Text(t) = v { t.clone() } else { String::new() } }
fn int(v: &Sql) -> i64 { if let Sql::Int(n) = v { *n } else { 0 } }
fn dashed(id: &[u8; 16]) -> String { value::uuid(id).text() }

impl Interp {
    fn default_setting(&self, meta: usize, id: String) -> Setting { let j = &self.cfg.jobs[meta]; Setting { id, meta, on: j.active, title: j.title.clone(), key: j.key.clone(), user: String::new(), count: j.count, interval: j.interval, schedule: j.schedule.clone(), params: Cargo::Array(vec![]) } }
    /// Every scheduled job of the base.
    pub fn regular_jobs(&self) -> Res<Vec<Setting>> {
        let mut all: Vec<(Setting, bool)> = self.cfg.jobs.iter().enumerate().filter(|j| j.1.predefined).map(|(k, j)| (self.default_setting(k, dashed(&j.id)), true)).collect();
        for r in self.db.rows("SELECT \"Ид\", \"Метаданные\", \"Использование\", \"Наименование\", \"Ключ\", \"Пользователь\", \"Повторов\", \"Интервал\", \"Расписание\", \"Параметры\" FROM \"_РегламентныеЗадания\" ORDER BY \"Ид\"", &[])? {
            // a job whose description has left the configuration
            let Some(meta) = self.cfg.jobs.iter().position(|j| dashed(&j.id) == txt(&r[1])) else { continue };
            let t = txt(&r[8]);
            let s = Setting { id: txt(&r[0]), meta, on: int(&r[2]) != 0, title: txt(&r[3]), key: txt(&r[4]), user: txt(&r[5]), count: int(&r[6]), interval: int(&r[7]), schedule: if t.is_empty() { None } else { Some(Schedule::read(&t)?) }, params: unpack(&self.cfg, &txt(&r[9])).ok_or_else(|| format!("Регламентное задание «{}»: параметры не читаются", txt(&r[3])))? };
            match all.iter_mut().find(|x| x.0.id == s.id) { Some(x) => x.0 = s, None => all.push((s, false)) }
        }
        Ok(all.into_iter().map(|x| x.0).collect())
    }
    fn regular(&self, s: Setting, stored: bool) -> Value {
        let schedule = if let Value::Obj(o) = schedule_value(s.schedule.clone().unwrap_or_default()) { o } else { unreachable!("a schedule is an object") };
        Value::obj(Obj::Job(Thing::Regular(Box::new(Regular { params: RefCell::new(s.params.value()), schedule: RefCell::new(schedule), set: RefCell::new(s), stored: Cell::new(stored) }))))
    }
    /// The description by `Метаданные.РегламентныеЗадания.X` or its name.
    fn job_meta(&self, v: &Value) -> Res<usize> {
        let n = match v { Value::Sys(k, p) if &**k == crate::metadata::META => p.strip_prefix("РегламентноеЗадание.").ok_or("Нужны метаданные регламентного задания")?.to_lowercase(), v => self.text(v)?.trim().to_lowercase() };
        self.cfg.jobs.iter().position(|j| j.name.to_lowercase() == n).ok_or_else(|| format!("Регламентное задание «{n}» не найдено в конфигурации").into())
    }
    /// Properties of `Метаданные.РегламентныеЗадания.X`.
    pub(crate) fn job_meta_get(&self, name: &str, low: &str) -> Option<Value> {
        let j = self.cfg.jobs.iter().find(|j| j.name == name)?;
        Some(match low {
            "имяметода" | "methodname" => Value::str(&j.method), "наименование" | "description" => Value::str(&j.title), "ключ" | "key" => Value::str(&j.key), "использование" | "use" => Value::Bool(j.active), "предопределенное" | "predefined" => Value::Bool(j.predefined),
            "количествоповторовприаварийномзавершении" | "restartcountonfailure" => Value::int(j.count), "интервалповтораприаварийномзавершении" | "restartintervalonfailure" => Value::int(j.interval),
            "расписание" | "schedule" => schedule_value(j.schedule.clone().unwrap_or_default()), _ => return None,
        })
    }
    pub(crate) fn regulars_call(&self, low: &str, a: &[Value]) -> Res<Option<Value>> {
        self.admin()?;
        let by_id = |id: &str| -> Res { Ok(self.regular_jobs()?.into_iter().find(|s| s.id == id).map_or(Value::Undefined, |s| self.regular(s, true))) };
        Ok(Some(match low {
            "найтипредопределенное" | "findpredefined" => {
                let k = self.job_meta(need(a, 0)?)?;
                if !self.cfg.jobs[k].predefined { return Err(format!("Регламентное задание «{}» не предопределённое", self.cfg.jobs[k].name).into()) }
                by_id(&dashed(&self.cfg.jobs[k].id))?
            }
            "найтипоуникальномуидентификатору" | "findbyuuid" => by_id(&self.text(need(a, 0)?)?.to_lowercase())?,
            "создатьрегламентноезадание" | "createscheduledjob" => { let k = self.job_meta(need(a, 0)?)?; self.regular(self.default_setting(k, dashed(&crate::db::new_id())), false) }
            "получитьрегламентныезадания" | "getscheduledjobs" => {
                let mut out = vec![];
                let want = crate::jobs::filter(given(a, 0))?;
                'jobs: for s in self.regular_jobs()? {
                    for (k, v) in &want {
                        let ok = match &**k {
                            "метаданные" | "metadata" => self.job_meta(v)? == s.meta,
                            "использование" | "use" => truth(v)? == s.on,
                            "предопределенное" | "predefined" => truth(v)? == self.cfg.jobs[s.meta].predefined,
                            "уникальныйидентификатор" | "uuid" => self.text(v)?.to_lowercase() == s.id,
                            "ключ" | "key" => self.text(v)? == s.key, "наименование" | "description" => self.text(v)? == s.title,
                            "имяметода" | "methodname" => self.cfg.jobs[s.meta].method.to_lowercase() == self.text(v)?.trim_start_matches("CommonModule.").to_lowercase(),
                            k => return Err(format!("ПолучитьРегламентныеЗадания: отбор «{k}» пока не поддерживается").into()),
                        };
                        if !ok { continue 'jobs }
                    }
                    out.push(self.regular(s, true));
                }
                Value::obj(Obj::Array(RefCell::new(out)))
            }
            "удалить" | "delete" => { let Value::Obj(o) = need(a, 0)? else { return Err("Нужно регламентное задание".into()) }; let Obj::Job(Thing::Regular(r)) = &**o else { return Err("Нужно регламентное задание".into()) }; self.drop_regular(r)?; Value::Undefined }
            _ => return Ok(None),
        }))
    }
    pub(crate) fn regular_get(&self, r: &Regular, low: &str) -> Res<Option<Value>> {
        let s = r.set.borrow();
        let j = &self.cfg.jobs[s.meta];
        Ok(Some(match low {
            "использование" | "use" => Value::Bool(s.on), "наименование" | "description" => Value::str(&s.title), "ключ" | "key" => Value::str(&s.key), "имяпользователя" | "username" => Value::str(&s.user),
            "количествоповторовприаварийномзавершении" | "restartcountonfailure" => Value::int(s.count), "интервалповтораприаварийномзавершении" | "restartintervalonfailure" => Value::int(s.interval),
            "расписание" | "schedule" => Value::Obj(r.schedule.borrow().clone()), "параметры" | "parameters" => r.params.borrow().clone(),
            "предопределенное" | "predefined" => Value::Bool(j.predefined), "метаданные" | "metadata" => crate::metadata::value(&format!("РегламентноеЗадание.{}", j.name)),
            "уникальныйидентификатор" | "uuid" => Value::Sys("УникальныйИдентификатор".into(), s.id.as_str().into()),
            "последнеезадание" | "lastjob" => self.last_run(&s)?.map_or(Value::Undefined, |t| Value::obj(Obj::Job(Thing::Task(t)))),
            _ => return Ok(None),
        }))
    }
    pub(crate) fn regular_set(&self, r: &Regular, low: &str, v: Value) -> Res<()> {
        let mut s = r.set.borrow_mut();
        match low {
            "использование" | "use" => s.on = truth(&v)?, "наименование" | "description" => s.title = self.text(&v)?, "ключ" | "key" => s.key = self.text(&v)?, "имяпользователя" | "username" => s.user = self.text(&v)?,
            "количествоповторовприаварийномзавершении" | "restartcountonfailure" => s.count = idx(&v)? as i64, "интервалповтораприаварийномзавершении" | "restartintervalonfailure" => s.interval = idx(&v)? as i64,
            "расписание" | "schedule" => match &v { Value::Obj(o) if schedule_of(&v).is_some() => *r.schedule.borrow_mut() = o.clone(), _ => return Err("Нужен объект РасписаниеРегламентногоЗадания".into()) },
            "параметры" | "parameters" => match &v { Value::Obj(o) if matches!(&**o, Obj::Array(_)) => *r.params.borrow_mut() = v, _ => return Err("Параметры задания: нужен массив".into()) },
            _ => return Err("Поле объекта недоступно для записи".into()),
        }
        Ok(())
    }
    pub(crate) fn regular_call(&self, r: &Regular, low: &str) -> Res<Option<Value>> {
        self.admin()?;
        match low {
            "записать" | "write" => {
                let mut s = r.set.borrow().clone();
                let (new, old) = (schedule_of(&Value::Obj(r.schedule.borrow().clone())).unwrap_or_default(), &self.cfg.jobs[s.meta]);
                // an empty schedule nobody has touched is still no schedule
                s.schedule = if s.schedule.is_none() && new == Schedule::default() { None } else { Some(new) };
                s.params = Cargo::of(&r.params.borrow()).map_err(|x| format!("Параметры регламентного задания: {x}"))?;
                let vals = [Sql::Text(s.id.clone()), Sql::Text(dashed(&old.id)), Sql::Int(s.on as i64), Sql::Text(s.title.clone()), Sql::Text(s.key.clone()), Sql::Text(s.user.clone()), Sql::Int(s.count), Sql::Int(s.interval), Sql::Text(s.schedule.as_ref().map(Schedule::write).unwrap_or_default()), Sql::Text(pack(&self.cfg, &s.params)?)];
                self.db.run("INSERT INTO \"_РегламентныеЗадания\"(\"Ид\", \"Метаданные\", \"Использование\", \"Наименование\", \"Ключ\", \"Пользователь\", \"Повторов\", \"Интервал\", \"Расписание\", \"Параметры\") VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) ON CONFLICT(\"Ид\") DO UPDATE SET \"Использование\" = excluded.\"Использование\", \"Наименование\" = excluded.\"Наименование\", \"Ключ\" = excluded.\"Ключ\", \"Пользователь\" = excluded.\"Пользователь\", \"Повторов\" = excluded.\"Повторов\", \"Интервал\" = excluded.\"Интервал\", \"Расписание\" = excluded.\"Расписание\", \"Параметры\" = excluded.\"Параметры\"", &vals)?;
                *r.set.borrow_mut() = s;
                r.stored.set(true);
            }
            "удалить" | "delete" => self.drop_regular(r)?,
            _ => return Ok(None),
        }
        Ok(Some(Value::Undefined))
    }
    fn drop_regular(&self, r: &Regular) -> Res<()> {
        let s = r.set.borrow();
        if self.cfg.jobs[s.meta].predefined { return Err("Предопределённое регламентное задание удалить нельзя: снимите Использование".into()) }
        if !r.stored.get() { return Err("Регламентное задание не записано".into()) }
        self.atomic(|| { for t in ["_РегламентныеЗадания", "_ЗапускиЗаданий"] { self.db.run(&format!("DELETE FROM \"{t}\" WHERE \"Ид\" = ?1"), &[Sql::Text(s.id.clone())])?; } Ok(()) })
    }
    /// `ПоследнееЗадание`: the job of this program, or what the scheduler has written about it.
    fn last_run(&self, s: &Setting) -> Res<Option<Arc<Task>>> {
        if let Some(t) = self.jobs.hub.last_of(&s.id) { return Ok(Some(t)) }
        Ok(last(&self.db, &s.id)?.map(|r| { let j = &self.cfg.jobs[s.meta]; Task::past(&r[0], &j.method, &s.key, &s.title, &s.id, int(&r[1]), int(&r[2]), State::by_name(&txt(&r[3])), txt(&r[4])) }))
    }
}
/// Run, start, end, state, error, how many times it was tried again.
fn last(db: &Db, id: &str) -> R<Option<[Sql; 6]>> {
    let r = db.rows("SELECT \"Запуск\", \"Начало\", \"Конец\", \"Состояние\", \"Ошибка\", \"Повтор\" FROM \"_ЗапускиЗаданий\" WHERE \"Ид\" = ?1 ORDER BY \"Начало\" DESC, \"Повтор\" DESC LIMIT 1", &[Sql::Text(id.into())])?.pop();
    Ok(r.and_then(|r| r.try_into().ok()))
}

// ---- the scheduler

impl Interp {
    /// On a server base a configuration leaves work to scheduled jobs. How many of them wait while no scheduler works; 0: there is nothing to say.
    pub fn jobs_wait(&self) -> R<usize> {
        if !self.db.is_pg() { return Ok(0) }
        let key = "hashtextextended('registr.jobs:' || current_schema(), 0)";
        // the lock is free: nobody runs them
        if !matches!(self.db.rows(&format!("SELECT pg_try_advisory_lock({key})"), &[])?.first().map(|r| &r[0]), Some(Sql::Bool(true))) { return Ok(0) }
        self.db.rows(&format!("SELECT pg_advisory_unlock({key})"), &[])?;
        Ok(self.regular_jobs().map_err(|x| x.to_string())?.iter().filter(|s| s.on && s.schedule.is_some()).count())
    }
}

struct Run { /** While it goes on, and until its end is written down. */ task: Option<Arc<Task>>, row: String, start: i64, end: i64, failed: bool, tries: i64, deadline: Option<i64> }
/// Starts jobs that are due. There is one for a base: the second one does not start.
pub struct Scheduler { i: Interp, runs: HashMap<String, Run>, _lock: Option<std::fs::File>, /** Messages of integration services. */ _queue: Option<crate::queue::Sender> }
impl Scheduler {
    pub fn start(i: Interp) -> R<Scheduler> {
        i.admin().map_err(|x| x.to_string())?;
        const TWO: &str = "Планировщик заданий этой базы уже работает";
        let lock = if i.db.is_pg() {
            // the server keeps it while this connection lives
            if !matches!(i.db.rows("SELECT pg_try_advisory_lock(hashtextextended('registr.jobs:' || current_schema(), 0))", &[])?.first().map(|r| &r[0]), Some(Sql::Bool(true))) { return Err(TWO.into()) }
            None
        } else {
            let p = format!("{}-jobs.lock", i.jobs.file().ok_or("Планировщику нужна база в файле или PostgreSQL: у базы в памяти не может быть второго соединения")?);
            let f = std::fs::File::options().create(true).truncate(false).write(true).open(&p).map_err(|x| format!("{p}: {x}"))?;
            match f.try_lock() { Ok(()) => Some(f), Err(std::fs::TryLockError::WouldBlock) => return Err(TWO.into()), Err(x) => return Err(format!("{p}: {x}")) }
        };
        i.db.run("UPDATE \"_ЗапускиЗаданий\" SET \"Состояние\" = ?1, \"Ошибка\" = ?2, \"Конец\" = \"Начало\" WHERE \"Состояние\" = ?3", &[Sql::Text(State::Failed.name().into()), Sql::Text("Работа планировщика была прервана".into()), Sql::Text(State::Active.name().into())])?;
        let queue = match i.jobs.file() { Some(b) => crate::queue::Sender::start(&i.cfg, b, Default::default())?, None => None };
        Ok(Scheduler { i, runs: HashMap::new(), _lock: lock, _queue: queue })
    }
    /// Jobs that are switched on: the name, and whether there is a schedule.
    pub fn jobs(&self) -> R<Vec<(String, bool)>> { Ok(self.i.regular_jobs().map_err(|x| x.to_string())?.iter().filter(|s| s.on).map(|s| (self.name(s), s.schedule.is_some())).collect()) }
    fn name(&self, s: &Setting) -> String { let j = &self.i.cfg.jobs[s.meta]; if j.predefined || s.title.is_empty() { j.name.clone() } else { format!("{} ({})", j.name, s.title) } }
    /// Takes note of the jobs that have ended and starts those that are due at `now`. Gives what happened, a line for each event. An error: the base does not answer at all.
    pub fn tick(&mut self, now: i64) -> R<Vec<String>> {
        let mut said = vec![];
        let all = self.i.regular_jobs().map_err(|x| x.to_string())?;
        let names: HashMap<&str, String> = all.iter().map(|s| (&*s.id, self.name(s))).collect();
        let name = |id: &str| names.get(id).cloned().unwrap_or_else(|| id.to_string());
        for (id, r) in &mut self.runs {
            let Some(t) = r.task.clone() else { continue };
            if !t.done() { if r.deadline.is_some_and(|d| now >= d) { t.cancel("Превышено время выполнения, заданное расписанием") } continue }
            let (state, error) = (t.state(), t.error().map_or(String::new(), |e| e.to_string()));
            // the end is written again the next time when the base is busy
            if let Err(x) = close(&self.i.db, id, &r.row, now.max(r.start), state, &error) { said.push(format!("{}: итог не записан, повторим: {x}", name(id))); continue }
            (r.task, r.end, r.failed) = (None, now.max(r.start), state == State::Failed);
            said.push(format!("{}: {}{}{error}", name(id), match state { State::Failed => "ошибка", State::Cancelled => "отменено", _ => "выполнено" }, if error.is_empty() { "" } else { ": " }));
        }
        for s in all.iter().filter(|s| s.on) {
            if let Err(x) = self.consider(s, now, &mut said) { said.push(format!("{}: {x}", self.name(s))) }
        }
        Ok(said)
    }
    fn consider(&mut self, s: &Setting, now: i64, said: &mut Vec<String>) -> R<()> {
        let Some(schedule) = &s.schedule else { return Ok(()) };
        if !self.runs.contains_key(&s.id) {
            if let Some(r) = last(&self.i.db, &s.id)? { self.runs.insert(s.id.clone(), Run { task: None, row: String::new(), start: int(&r[1]), end: int(&r[2]), failed: txt(&r[3]) == State::Failed.name(), tries: int(&r[5]), deadline: None }); }
        }
        let was = self.runs.get(&s.id);
        if was.is_some_and(|r| r.task.is_some()) { return Ok(()) }
        let again = was.is_some_and(|r| r.failed && r.tries < s.count && now >= r.end + s.interval);
        if !again && !schedule.due(now, was.map(|r| r.start), was.map(|r| r.end)) { return Ok(()) }
        let tries = if again { was.map_or(0, |r| r.tries + 1) } else { 0 };
        let row = dashed(&crate::db::new_id());
        self.i.db.run("INSERT INTO \"_ЗапускиЗаданий\"(\"Запуск\", \"Ид\", \"Начало\", \"Состояние\", \"Повтор\") VALUES(?1, ?2, ?3, ?4, ?5)", &[Sql::Text(row.clone()), Sql::Text(s.id.clone()), Sql::Int(now), Sql::Text(State::Active.name().into()), Sql::Int(tries)])?;
        let Cargo::Array(args) = s.params.clone() else { return Err("параметры не массив".into()) };
        let title = if s.title.is_empty() { self.i.cfg.jobs[s.meta].name.clone() } else { s.title.clone() };
        let r = self.i.start_job(Order { method: self.i.cfg.jobs[s.meta].method.clone(), args, key: s.key.clone(), title, regular: s.id.clone(), user: s.user.clone(), about: (format!("РегламентноеЗадание.{}", self.i.cfg.jobs[s.meta].name), s.title.clone()) });
        let mut run = Run { task: None, row, start: now, end: now, failed: false, tries, deadline: schedule.deadline(now) };
        match r {
            Ok(t) => { said.push(format!("{}: начато{}", self.name(s), if again { format!(", повтор {tries}") } else { String::new() })); run.task = Some(t) }
            Err(x) => { let x = x.to_string(); said.push(format!("{}: не запущено: {x}", self.name(s))); run.failed = true; let r = close(&self.i.db, &s.id, &run.row, now, State::Failed, &x); self.runs.insert(s.id.clone(), run); return r }
        }
        self.runs.insert(s.id.clone(), run);
        Ok(())
    }
}
/// Writes the end of a run and forgets the oldest ones of this job.
fn close(db: &Db, id: &str, row: &str, end: i64, state: State, error: &str) -> R<()> {
    db.atomic(|| {
        db.run("UPDATE \"_ЗапускиЗаданий\" SET \"Конец\" = ?1, \"Состояние\" = ?2, \"Ошибка\" = ?3 WHERE \"Запуск\" = ?4", &[Sql::Int(end), Sql::Text(state.name().into()), Sql::Text(error.into()), Sql::Text(row.into())])?;
        db.run(&format!("DELETE FROM \"_ЗапускиЗаданий\" WHERE \"Ид\" = ?1 AND \"Запуск\" NOT IN (SELECT \"Запуск\" FROM \"_ЗапускиЗаданий\" WHERE \"Ид\" = ?1 ORDER BY \"Начало\" DESC, \"Повтор\" DESC LIMIT {KEPT})"), &[Sql::Text(id.into())]).map(|_| ())
    })
}
